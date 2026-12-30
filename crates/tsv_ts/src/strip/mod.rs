//! The source type strip: TypeScript source in, JS source out, by blanking.
//!
//! Every type-only range becomes whitespace — one space per UTF-16 unit, with each line
//! terminator inside it kept verbatim — so every surviving character keeps its line and
//! UTF-16 column and no sourcemap is needed. The only other bytes written are single
//! `;` / `(` / `)` substitutions inside a blanked range, where pure blanking would let ASI
//! (or a line break before `=>` or a call's `(`) change the parse. TypeScript with runtime
//! semantics (`enum`, a value `namespace`, parameter properties, `import =`, `export =`,
//! `<T>x`) is refused, never transformed.
//!
//! The verdicts are TypeScript's erasure semantics, the ones ts-blank-space and Node's
//! `module.stripTypeScriptTypes` share. They are not the Svelte compiler's: that product
//! erases a tree, follows Svelte's own oracle, and shares no code with this one.
//!
//! The parse goal is the format path's (`strip_into`): a named goal is exact, and an
//! unset one reads the source as a module, retried as a script only if that fails. No
//! verdict below depends on the goal; a script's `with` body is one more lone statement
//! body.
//!
//! Two passes after the parse: one walk over the AST (`walk`) collects the type-only ranges,
//! the hazard substitutions and the refusals, locating the bytes the AST holds no position
//! for (a modifier keyword, a `?` / `!` mark, a paren the parser stripped) with
//! `tsv_lang::source_scan`; then one copy of the source (`blank`) writes the blanks. The
//! strip shares nothing with the printer. The same walk, in its imports mode, is what
//! `crate::parse_imports` collects import records with; the strip's walk collects none,
//! and [`strip_and_parse_imports`]'s collects them as it strips, from the one parse.
//!
//! **The hazards.** Each substitution is one character inside a blanked range:
//!
//! - a `;` starting a statement or class member blanked whole after JS that does not end in
//!   `;` (`let x = y⏎type T = 1⏎(z)`), in ts-blank-space's cases, plus one: a statement
//!   blanked whole as the lone body of an `if` / loop / label / `with` always becomes `;`,
//!   so the output stays JS and the statement after it cannot become the body
//!   (`if (a) g()`). An overload signature never reaches that position: the parser refuses
//!   a function declaration, a bodiless one included, as a lone body and as a labelled item.
//!   An `abstract` class does reach it, as TypeScript accepts one there, and is refused:
//!   its blanked `abstract` would leave a class declaration as the body, which no JS parse
//!   accepts.
//!   A bodiless class member (an overload, an abstract method, an index signature) is a
//!   statement or class member blanked whole in this sense, its `;` written as
//!   ts-blank-space writes it: after a `}` too, with the state the class head left for the
//!   first member, and not after an empty member's `;`;
//! - a `;` starting an overload signature statement after a statement left open — one with
//!   no `;` — where the line after it would continue that statement: it opens with `(`, `[`,
//!   a template, a generic arrow's `<`, `+` / `-` (not `++` / `--`) or `/`, and only with an
//!   operator after a postfix `++` / `--`. ts-blank-space misses these;
//! - a `;` in place of a statement-final `as` / `satisfies` (`let x = y as T⏎(z)`);
//! - a `;` in place of a blanked first modifier before a field's computed key or key named
//!   `in` / `instanceof` (`a = x⏎private in`, which would read `x in …`), and, after JS that
//!   does not end in `;`, before a method's computed key, generator `*` or key named `in` /
//!   `instanceof` (`m() {}⏎protected *gen() {}`), ts-blank-space's cases;
//! - a `;` in place of the first blanked `?` / `!` or `:` of a field named `get`, `set` or
//!   `static` with no initializer, which would otherwise prefix the next member as that
//!   keyword (`get: T⏎foo() {}` would read a getter);
//! - a `)` moved to the end of an arrow's blanked return type when a line break precedes
//!   the `=>`, and a `(` moved to the start of blanked type parameters when a line break
//!   precedes the parameters' `(`.
//!
//! A line break here is any ECMAScript line terminator (LF, CR, U+2028, U+2029), where
//! ts-blank-space tests LF alone.
//!
//! **Assumed tsc-checked.** The parser accepts some shapes tsc rejects that carry a value —
//! a class field `declare x = 1` or `abstract x = 1`, `declare let a = 1`, a bodied member
//! of a `declare class` or `declare namespace`. Each is blanked whole, as ts-blank-space
//! blanks it (Node refuses some), so the value it would have carried is silently gone;
//! refusing them is the diagnostics layer's job, not the strip's.
//!
//! The fixtures under `tests/fixtures_strip/` define the output, graded by
//! `tests/strip_fixtures_tests.rs`.

mod blank;
mod scan;
pub(crate) mod walk;

use std::cell::Cell;
use std::fmt;
use std::ops::Range;

use tsv_lang::{Error, ErrorKind, ErrorReport, Span};

use crate::__private::Reading;
use crate::Goal;
use crate::ast::{AstView, Program};
use crate::imports::Imports;

use blank::Edit;

/// Strip the types from TypeScript `source`, keeping every surviving character at its line
/// and UTF-16 column.
///
/// No goal is named, so the source is read as [`format()`](crate::format()) reads it: as a
/// module, retried as a script only if that fails (see [Goals](crate#goals)). The output is
/// JS at the goal the source was read at; nothing the walk decides depends on the goal.
/// [`strip_with`] names one exactly.
///
/// ```
/// use tsv_ts::{Span, StripError, StripRefusedConstruct, strip};
///
/// assert_eq!(strip("let x: number = 1;").unwrap().code, "let x         = 1;");
///
/// // an angle-bracket assertion cannot be blanked away: refused, with its span
/// let source = "let x = <T>y;";
/// let error = strip(source).unwrap_err();
/// let StripError::Refused { construct, .. } = &error else {
///     panic!("expected a refusal");
/// };
/// assert_eq!(*construct, StripRefusedConstruct::TypeAssertion);
/// assert_eq!(construct.as_str(), "type_assertion");
/// // the refused bytes, and where they start as the JS a binding returns reports it
/// assert_eq!(error.span(), Some(Span { start: 8, end: 12 }));
/// let report = error.to_report().unwrap();
/// assert_eq!((report.start.line, report.start.column), (1, 8));
/// assert_eq!(error.message(), "cannot strip an angle-bracket type assertion");
/// assert_eq!(error.to_string(), "cannot strip an angle-bracket type assertion (1:9)");
/// assert_eq!(
///     format!("{error:#}"),
///     "cannot strip an angle-bracket type assertion\n1:9 let x = <T>y;\n            ^ here"
/// );
/// ```
///
/// Runs on this thread's parked stores, kept for the next call while they hold at most 1 MiB
/// and released when the thread exits ([Memory](crate#memory)).
///
/// # Errors
///
/// [`StripError::Parse`] when `source` does not parse at either goal (the error reported
/// is the one [Goals](crate#goals) picks); [`StripError::Refused`] when it holds
/// TypeScript syntax that type blanking cannot erase.
pub fn strip(source: &str) -> Result<Stripped, StripError> {
    strip_one_shot(source, None)
}

/// How [`strip_with`] and [`strip_and_parse_imports_with`] parse.
///
/// The default is [`strip`]'s: no goal named, so `Module`, retried at `Script` only if that
/// fails ([Goals](crate#goals)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct StripOptions {
    goal: Option<Goal>,
}

impl StripOptions {
    /// The default options: no goal named.
    #[must_use]
    pub const fn new() -> Self {
        Self { goal: None }
    }

    /// Parse at exactly `goal`, with no Module-to-Script fallback: a source the goal's
    /// grammar rejects is a [`StripError::Parse`] even when the other goal would accept it.
    /// Default: none, the fallback of [Goals](crate#goals).
    #[must_use]
    pub const fn goal(mut self, goal: Goal) -> Self {
        self.goal = Some(goal);
        self
    }
}

/// [`strip`] under `options`: the goal it parses at.
///
/// ```
/// use tsv_ts::{Goal, StripError, StripOptions, strip_with};
///
/// let source = "import a from 'b'; let x: T;";
/// let at = |goal| StripOptions::new().goal(goal);
/// assert!(matches!(strip_with(source, at(Goal::Script)), Err(StripError::Parse(_))));
/// assert_eq!(
///     strip_with(source, at(Goal::Module)).unwrap().code,
///     "import a from 'b'; let x   ;"
/// );
/// ```
///
/// Runs on this thread's parked stores, kept for the next call while they hold at most 1 MiB
/// and released when the thread exits ([Memory](crate#memory)).
///
/// # Errors
///
/// [`StripError::Parse`] when `source` does not parse at the options' goal (under both
/// goals when none is named, as [`strip`]); [`StripError::Refused`] as [`strip`].
pub fn strip_with(source: &str, options: StripOptions) -> Result<Stripped, StripError> {
    strip_one_shot(source, options.goal)
}

/// The one-shot strips: this thread's parked stores, or fresh ones sized for `source`
/// ([`crate::ast::AstStores::for_source`]), parked back capped on return
/// (`crate::ast::with_one_shot_stores`) — the [`Stripped`] output is owned. The walk's edit
/// list is a fresh one, which leaves [`strip_into`]'s parked list alone.
fn strip_one_shot(source: &str, goal: Option<Goal>) -> Result<Stripped, StripError> {
    crate::ast::with_one_shot_stores(source.len(), |stores| {
        let program = crate::__private::parse_or_fallback_into(source, Reading::ts(goal), stores)
            .map_err(StripError::Parse)?;
        strip_program(source, &program, stores.view(), Vec::new()).1
    })
}

/// The strip of a JS module read as JS ([`Dialect::Js`](crate::dialect::Dialect::Js)), where
/// a `<` behind an operand is a comparison. TypeScript that parse still takes is blanked or
/// refused as [`strip`] does, so text the strip made of TypeScript comes back unchanged.
pub fn strip_js_module(source: &str) -> Result<Stripped, StripError> {
    let parsed = crate::__private::parse_as(source, Reading::js(Some(Goal::Module)))
        .map_err(StripError::Parse)?;
    strip_program(source, &parsed.program, parsed.stores.view(), Vec::new()).1
}

/// [`strip`] and [`parse_imports`](crate::parse_imports()) in one parse and one walk: the
/// JS, and the import records of the source it was stripped from.
///
/// The pair is exactly what the two calls return apart — the code [`strip`]'s, the records
/// and `has_module_syntax` [`parse_imports`](crate::parse_imports())' — for every source
/// the strip accepts; a source it refuses is the same [`StripError`], with no records. The
/// walk collects as it strips, so a loader wanting both pays for the walk once; plain
/// [`strip`] collects nothing, and pays for no record. The goal is read as [`strip`] reads
/// it: a module, retried as a script only if that fails (see [Goals](crate#goals));
/// [`strip_and_parse_imports_with`] names one exactly.
///
/// ```
/// use tsv_ts::{ImportRecordKind, TypeOnly, strip_and_parse_imports};
///
/// # fn main() -> Result<(), tsv_ts::StripError> {
/// let source = "import type {T} from './t';\nconst b: T = await import('./b');";
/// let (stripped, imports) = strip_and_parse_imports(source)?;
/// assert_eq!(
///     stripped.code,
///     "                           \nconst b    = await import('./b');"
/// );
/// assert!(imports.has_module_syntax);
/// let [t, b] = &imports.records[..] else {
///     panic!("two records");
/// };
/// // the type-only import is a record, though the strip blanks it
/// assert_eq!((t.kind, t.type_only), (ImportRecordKind::Static, Some(TypeOnly::Statement)));
/// assert_eq!(b.kind, ImportRecordKind::Dynamic);
/// // every span is a byte range of the source, not of the code
/// assert_eq!(b.specifier.map(|s| s.text(source)), Some("./b"));
/// # Ok(())
/// # }
/// ```
///
/// Runs on this thread's parked stores, kept for the next call while they hold at most 1 MiB
/// and released when the thread exits ([Memory](crate#memory)).
///
/// # Errors
///
/// As [`strip`].
pub fn strip_and_parse_imports(source: &str) -> Result<(Stripped, Imports), StripError> {
    strip_and_parse_imports_one_shot(source, None)
}

/// [`strip_and_parse_imports`] under `options`: the pair [`strip_with`] and
/// [`parse_imports_with`](crate::parse_imports_with()) return apart at the same goal.
///
/// ```
/// use tsv_ts::{Goal, StripError, StripOptions, strip_and_parse_imports_with};
///
/// let source = "import a from 'a'; let x: T;";
/// let at = |goal| StripOptions::new().goal(goal);
/// assert!(matches!(
///     strip_and_parse_imports_with(source, at(Goal::Script)),
///     Err(StripError::Parse(_))
/// ));
/// let (stripped, imports) = strip_and_parse_imports_with(source, at(Goal::Module)).unwrap();
/// assert_eq!(stripped.code, "import a from 'a'; let x   ;");
/// assert_eq!(imports.records.len(), 1);
/// ```
///
/// Runs on this thread's parked stores, kept for the next call while they hold at most 1 MiB
/// and released when the thread exits ([Memory](crate#memory)).
///
/// # Errors
///
/// As [`strip_with`].
pub fn strip_and_parse_imports_with(
    source: &str,
    options: StripOptions,
) -> Result<(Stripped, Imports), StripError> {
    strip_and_parse_imports_one_shot(source, options.goal)
}

/// [`strip_and_parse_imports`] and [`strip_and_parse_imports_with`] over this thread's parked stores,
/// parked back capped on return, as [`strip_one_shot`]'s — the output is owned. The parse is
/// [`strip_into`]'s.
fn strip_and_parse_imports_one_shot(
    source: &str,
    goal: Option<Goal>,
) -> Result<(Stripped, Imports), StripError> {
    crate::ast::with_one_shot_stores(source.len(), |stores| {
        let program = crate::__private::parse_or_fallback_into(source, Reading::ts(goal), stores)
            .map_err(StripError::Parse)?;
        let mut walk = walk::Walk::new(source, walk::Mode::StripAndParseImports, stores.view());
        walk.program(&program);
        let (mut edits, imports) = walk.finish_with_imports()?;
        Ok((stripped(source, &mut edits), imports))
    })
}

/// The strip into a caller's `stores` — the hidden warm twin of [`strip`] and
/// [`strip_with`], for a path that keeps the stores across sources (the bindings'
/// per-thread stores; the CLI hands it fresh ones). The walk's edit list is the thread's
/// parked one (`PARKED_EDITS`), taken for the call and parked back cleared, so a thread
/// stripping source after source allocates it once; the one-shot pair walks into a fresh
/// list and leaves the parked one alone.
///
/// The parse is `__private::parse_or_fallback`'s: `Some(goal)` is exact, and
/// `None` parses at `Module`, retried at `Script` only if that fails.
///
/// # Errors
///
/// As [`strip`].
pub fn strip_into(
    source: &str,
    goal: Option<Goal>,
    stores: &mut crate::ast::AstStores,
) -> Result<Stripped, StripError> {
    let program = crate::__private::parse_or_fallback_into(source, Reading::ts(goal), stores)
        .map_err(StripError::Parse)?;
    let edits = PARKED_EDITS.try_with(Cell::take).unwrap_or_default();
    let (edits, result) = strip_program(source, &program, stores.view(), edits);
    // a call from a thread-local destructor may outlive the parked list; it then parks nothing
    let _ = PARKED_EDITS.try_with(|parked| parked.set(edits));
    result
}

thread_local! {
    /// This thread's parked edit list: [`strip_into`] takes it out for its walk and parks it
    /// back cleared, keeping its capacity, as a store keeps its own across a park, and like
    /// theirs it is never trimmed. Empty until the thread's first strip with an edit; a call
    /// that panics or traps with the list taken leaves the slot empty, and the next strip
    /// starts a fresh one. A slot of the thread's rather than a field of
    /// [`crate::ast::AstStores`]: every package's stores — the format and parse builds',
    /// which never strip, and a Svelte document's TypeScript half — would carry that field and
    /// drop it, where this slot is linked by the strip alone.
    static PARKED_EDITS: Cell<Vec<Edit>> = const { Cell::new(Vec::new()) };
}

/// The strip of parsed `program`, its edits collected into `edits` (empty, its capacity
/// reused), which come back cleared beside the result — a refused strip's too.
fn strip_program(
    source: &str,
    program: &Program,
    view: AstView<'_>,
    edits: Vec<Edit>,
) -> (Vec<Edit>, Result<Stripped, StripError>) {
    let mut walk = walk::Walk::with_edits(source, walk::Mode::Strip, view, edits);
    walk.program(program);
    let (mut edits, verdict) = walk.finish();
    let result = verdict.map(|()| stripped(source, &mut edits));
    edits.clear();
    (edits, result)
}

/// The JS a walk's `edits` make of `source`.
#[inline]
fn stripped(source: &str, edits: &mut [Edit]) -> Stripped {
    // nothing type-only: the source is the JS, copied once with no walk over the edits
    let code = if edits.is_empty() {
        source.to_owned()
    } else {
        blank::apply(source, edits)
    };
    Stripped { code }
}

/// A successful [`strip`]: the JS alone. [`strip_and_parse_imports`] hands the import records
/// out beside it, so `strip` collects none.
///
/// ```
/// # fn main() -> Result<(), tsv_ts::StripError> {
/// let stripped = tsv_ts::strip("function f<T>(a: T): T { return a; }")?;
/// assert_eq!(stripped.code, "function f   (a   )    { return a; }");
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Stripped {
    /// The JS: the source with every type-only range blanked, the source itself when
    /// nothing is type-only.
    pub code: String,
}

// A new variant compiles silently at every in-workspace match, which `#[non_exhaustive]`
// forces to carry a `_` arm: give it an arm of its own in tsv_wasm's and tsv_napi's
// `strip_typescript` and in tsv_debug's `strip` command and strip-fixture grader.
/// Why [`strip`] produced no output. Either way the failure is a [`Error`]
/// ([`StripError::error`]), so it displays, spans and reports as every other tsv error does:
/// one line under `{}`, the `line:col` header, excerpt and caret under `{:#}`.
///
/// ```
/// use tsv_ts::{ErrorKind, StripError, StripRefusedConstruct, strip};
///
/// match strip("enum E { A }") {
///     Err(StripError::Refused { construct, .. }) => {
///         assert_eq!(construct, StripRefusedConstruct::Enum);
///     }
///     other => panic!("expected a refusal, got {other:?}"),
/// }
/// let err = strip("let x =").unwrap_err();
/// assert!(matches!(err, StripError::Parse(_)));
/// assert_eq!(err.kind(), ErrorKind::Syntax);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StripError {
    /// The source does not parse. Transparent: it displays as the inner [`Error`] does, and
    /// [`std::error::Error::source`] answers the inner error's own `source()` rather than the
    /// inner error itself, so an error-chain printer prints its message once.
    Parse(Error),
    /// The source holds TypeScript syntax that type blanking cannot erase: a construct
    /// with runtime semantics, an assertion whose blanking would regroup the expression, or
    /// an `abstract` class where blanking leaves a declaration no JS statement position takes.
    /// Fields may be added, so a pattern over it takes `..`.
    #[non_exhaustive]
    Refused {
        /// What was refused.
        construct: StripRefusedConstruct,
        /// The refusal as an [`Error`] of [`ErrorKind::Refusal`]: its span the refused
        /// construct's bytes, its message `cannot strip <the construct>` over the frame of
        /// the span's start ([`Error::to_report`]'s `start`).
        error: Error,
    },
}

/// The TypeScript [`strip`] refuses: syntax that type blanking cannot erase, because
/// erasure would have to transform it rather than blank it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum StripRefusedConstruct {
    /// A non-`declare` `enum`, `const enum` included.
    Enum,
    /// A non-`declare` `namespace` holding a value member.
    ValueNamespace,
    /// A parameter property: `public` / `private` / `protected` / `readonly` / `override`
    /// on a constructor parameter. The span is the first such modifier.
    ParameterProperty,
    /// `import x = require('y')` / `import x = A.B`, `import type` and `export import`
    /// included.
    ImportEquals,
    /// `export = x`.
    ExportEquals,
    /// An angle-bracket type assertion, `<T>x`.
    TypeAssertion,
    /// An `as` / `satisfies` whose blanking would change how the expression around it
    /// groups: a binary operator after the assertion that binds tighter than the one inside
    /// it, so the blanked `a + b as T / c` reads `a + (b / c)` (a different program); or a
    /// unary operand of `**`, so the blanked `-a as T ** 2` reads `-a ** 2` (a syntax
    /// error). The span is the assertion expression.
    AssertionGrouping,
    /// An `abstract` class as the lone body of an `if` / `else`, a loop or a `with`
    /// (`if (a) abstract class C {}`), or as a labelled item (`l: abstract class C {}`): blanking its `abstract` leaves a class declaration
    /// there, which is no JS `Statement`, and no blank or one-character substitution makes
    /// it one. A `declare abstract class` there blanks whole, as any statement does. The
    /// span is the `abstract` keyword.
    AbstractClassBody,
}

impl StripRefusedConstruct {
    /// The construct's wire name — snake_case, the `construct` a JS refusal carries
    /// (`enum`, `value_namespace`, `parameter_property`, `import_equals`, `export_equals`,
    /// `type_assertion`, `assertion_grouping`, `abstract_class_body`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Enum => "enum",
            Self::ValueNamespace => "value_namespace",
            Self::ParameterProperty => "parameter_property",
            Self::ImportEquals => "import_equals",
            Self::ExportEquals => "export_equals",
            Self::TypeAssertion => "type_assertion",
            Self::AssertionGrouping => "assertion_grouping",
            Self::AbstractClassBody => "abstract_class_body",
        }
    }

    /// The construct as a refusal's message names it, after `cannot strip `: the message's
    /// wording, read only by the refusal's own rendering.
    #[must_use]
    pub(crate) const fn description(self) -> &'static str {
        match self {
            Self::Enum => "an enum",
            Self::ValueNamespace => "a namespace with a value member",
            Self::ParameterProperty => "a parameter property",
            Self::ImportEquals => "an 'import =' declaration",
            Self::ExportEquals => "an 'export =' assignment",
            Self::TypeAssertion => "an angle-bracket type assertion",
            Self::AssertionGrouping => "an assertion whose blanking would regroup its expression",
            Self::AbstractClassBody => "an abstract class as a statement body",
        }
    }
}

impl StripError {
    /// A refusal of `construct` over the bytes `span` of `source`, the text that was stripped.
    fn refused(construct: StripRefusedConstruct, source: &str, span: Range<usize>) -> Self {
        let message = format!("cannot strip {}", construct.description());
        let error = Error::refusal(
            &message,
            source,
            span.start,
            span.end,
            crate::WIRE_COORDINATES,
        );
        StripError::Refused { construct, error }
    }

    /// The failure as a [`Error`]: a parse error's own, or the refusal's — one
    /// type to print, span and report whichever variant it is.
    #[must_use]
    pub fn error(&self) -> &Error {
        match self {
            Self::Parse(error) | Self::Refused { error, .. } => error,
        }
    }

    /// What kind of failure this is: a refusal ([`ErrorKind::Refusal`]) for
    /// [`StripError::Refused`], and the parse error's own kind for
    /// [`StripError::Parse`] — a syntax error, a depth limit or a source over the size cap.
    #[must_use]
    pub fn kind(&self) -> ErrorKind {
        self.error().kind()
    }

    /// What went wrong, on one line and without where — [`Error::message`]: a parse error's
    /// own, or the refusal's `cannot strip …` naming the construct. Every failure has one,
    /// a source over the size cap included, and it equals [`StripError::to_report`]'s
    /// `message` whenever that is `Some`. Composed on each call (an allocated `String`).
    #[must_use]
    pub fn message(&self) -> String {
        self.error().message()
    }

    /// The failure's byte range in the source that was stripped — UTF-8 byte offsets, not
    /// the UTF-16 wire coordinates [`StripError::to_report`] gives. A parse error's is
    /// [`Error::span`] (an empty `p..p` at a syntax error or a depth limit, `None` for a
    /// source over the size cap); a refusal's is the refused construct's bytes.
    #[must_use]
    pub fn span(&self) -> Option<Span> {
        self.error().span()
    }

    /// The failure as a binding reports it — [`Error::to_report`]: `None` only for a source
    /// over the size cap; a refusal always reports.
    #[must_use]
    pub fn to_report(&self) -> Option<ErrorReport> {
        self.error().to_report()
    }
}

/// The inner [`Error`]'s own display, for both variants: one line, the frame under `{:#}`.
impl fmt::Display for StripError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.error(), f)
    }
}

// A strip's output and its failure cross threads (a loader's worker pool), a failure
// outlives the call (a boxed `dyn Error`), and both are held across a caught panic
// (`catch_unwind` around a call); pin that so a field added later cannot take it away
// unnoticed.
const _: () = {
    const fn assert_auto_traits<
        T: Send + Sync + std::panic::UnwindSafe + std::panic::RefUnwindSafe + 'static,
    >() {
    }
    assert_auto_traits::<StripError>();
    assert_auto_traits::<Stripped>();
};

// Its docs render on `Error`'s page in every crate re-exporting it (`tsv_svelte`'s, where
// no strip type is public), so they link nothing.
/// A strip's failure as its `Error`, so `?` carries it into a function returning
/// `tsv_ts::Result`: a refusal's construct is dropped, its kind (`Refusal`), message and
/// span kept.
///
/// ```
/// fn strip_code(source: &str) -> tsv_ts::Result<String> {
///     Ok(tsv_ts::strip(source)?.code)
/// }
///
/// assert_eq!(strip_code("let x: number = 1;")?, "let x         = 1;");
/// let err = strip_code("enum E {}").unwrap_err();
/// assert_eq!(err.kind(), tsv_ts::ErrorKind::Refusal);
/// assert_eq!(err.message(), "cannot strip an enum");
/// # Ok::<(), tsv_ts::Error>(())
/// ```
impl From<StripError> for Error {
    fn from(error: StripError) -> Self {
        match error {
            StripError::Parse(error) | StripError::Refused { error, .. } => error,
        }
    }
}

impl std::error::Error for StripError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        // transparent, as `Display` is: the inner error's own source, never itself
        std::error::Error::source(self.error())
    }
}

#[cfg(test)]
mod tests {
    use super::{Reading, StripError, StripRefusedConstruct, strip};
    use tsv_lang::Span;

    /// A strip collecting the records blanks what the strip's walk blanks — the mode adds
    /// records, never an edit, over a source the strip does not refuse — and an imports walk,
    /// whose edits nothing reads, pushes none.
    #[test]
    fn the_combined_mode_edits_as_the_strip_does_and_the_imports_mode_not_at_all() {
        for source in [
            "import a, {type B} from './a';\nexport * as c from './c' with {type: 'json'};",
            "import type {T} from './t';\nimport {type U} from './u';\nexport type {V} from './v';",
            "class C { [import('./k')] = import('./v'); static { x as T; } }",
            "for await (const a of import('./a')) {}\nawait using b = c;",
            "const f = <T,>(a: T) => import.meta.url as string;",
            "let a: { [import('./t')]: number } = {};\nexport default a!;",
        ] {
            let program = crate::__private::parse_or_fallback(source, Reading::default())
                .expect("the source parses");
            let edits = |mode| {
                let mut walk = super::walk::Walk::new(source, mode, program.view());
                walk.program(&program);
                let (edits, verdict) = walk.finish();
                verdict.expect("the source strips");
                edits
            };
            let code = |mode| super::blank::apply(source, &mut edits(mode));
            let imports = edits(super::walk::Mode::Imports);
            assert_eq!((imports.len(), imports.capacity()), (0, 0), "{source:?}");
            assert_eq!(
                code(super::walk::Mode::StripAndParseImports),
                code(super::walk::Mode::Strip),
                "{source:?}"
            );
            let (stripped, imports) =
                super::strip_and_parse_imports(source).expect("the source strips");
            assert_eq!(
                stripped,
                strip(source).expect("the source strips"),
                "{source:?}"
            );
            assert_eq!(
                imports,
                crate::parse_imports(source).expect("the source parses"),
                "{source:?}"
            );
        }
    }

    /// Where the strip refuses, the combined entry refuses with the same error — though an
    /// imports walk would collect records there, the combined walk hands back none.
    #[test]
    fn the_combined_entry_refuses_as_the_strip_does() {
        for source in [
            "enum E { A = (import('a'), 1) }",
            "namespace N { export const a = import('a'); }",
            "export = import('a');",
            "let a = b + import('a') as T / d;",
            "import a = require('a');",
            "let x = <T>import('a');",
            "if (a) abstract class C { m = import('a'); }",
            "let x =",
        ] {
            assert_eq!(
                super::strip_and_parse_imports(source).map(|(stripped, _)| stripped),
                strip(source),
                "{source:?}"
            );
            assert!(strip(source).is_err(), "{source:?} is not refused");
        }
    }

    /// The thread's parked edit list, read in place: its address and capacity. A parked list
    /// is always empty.
    fn parked_edits() -> (*const super::Edit, usize) {
        super::PARKED_EDITS.with(|parked| {
            let edits = parked.take();
            assert!(
                edits.is_empty(),
                "a parked edit list holds {} edits",
                edits.len()
            );
            let shape = (edits.as_ptr(), edits.capacity());
            parked.set(edits);
            shape
        })
    }

    /// A warm strip keeps its edit list across sources and stores: the thread's first strip
    /// with an edit allocates it, every later one — a refused one, one with nothing
    /// type-only, one into other stores — reuses that allocation, and each strips as a
    /// one-shot strip does, which leaves the parked list alone.
    #[test]
    fn warm_strips_reuse_the_parked_edits_and_strip_as_a_one_shot_does() {
        let sources = [
            "let a: T = 1;\n",
            "function f<T>(a: T): T { return a; }\nlet b = 1 as T;\n",
            "enum E { A }\nlet c: T;\n",
            "let d = 1;\n",
            "let e =",
        ];
        assert_eq!(
            parked_edits().1,
            0,
            "nothing is parked before the thread's first strip"
        );
        let mut first = crate::__private::WarmStores::default();
        let mut second = crate::__private::WarmStores::default();
        let mut parked = None;
        for round in 0..2 {
            for source in sources {
                let stores = if round == 0 { &mut first } else { &mut second };
                let warm = stores.with(|stores| super::strip_into(source, None, stores));
                let before = parked_edits();
                assert_eq!(warm, strip(source), "{source:?}");
                assert_eq!(parked_edits(), before, "a one-shot strip parks nothing");
                match parked {
                    None if before.1 != 0 => parked = Some(before),
                    None => {}
                    Some(parked) => assert_eq!(before, parked, "{source:?} reallocated"),
                }
            }
        }
        assert_eq!(
            parked.map(|(_, capacity)| capacity),
            Some(super::walk::EDITS_FIRST_CAPACITY),
            "the first edit allocates the first capacity"
        );
    }

    fn strip_error(source: &str) -> StripError {
        match strip(source) {
            Err(error) => error,
            Ok(stripped) => panic!("expected a strip error, stripped to {:?}", stripped.code),
        }
    }

    /// A refusal's message reads like a parse error's: the construct, then the `line:col`
    /// header of the span's start (1-based column, UTF-16 units), the line, a caret.
    #[test]
    fn refusal_message_names_the_construct_at_its_point() {
        let source = "let \u{1d49c}: T = 1;\nenum E {}\n";
        let error = strip_error(source);
        assert!(matches!(
            error,
            StripError::Refused {
                construct: StripRefusedConstruct::Enum,
                ..
            }
        ));
        assert_eq!(error.to_string(), "cannot strip an enum (2:1)");
        assert_eq!(
            format!("{error:#}"),
            "cannot strip an enum\n2:1 enum E {}\n    ^ here"
        );
        assert_eq!(error.kind(), tsv_lang::ErrorKind::Refusal);
        assert_eq!(error.message(), "cannot strip an enum");
        let report = error.to_report().expect("a refusal reports");
        assert_eq!(report.message, error.message());
        assert_eq!(report.frame, "2:1 enum E {}\n    ^ here");
        assert_eq!((report.start.line, report.start.column), (2, 0));
    }

    /// A refusal's span is the refused construct's UTF-8 bytes — counted past a
    /// four-byte character, two UTF-16 units on the wire — and a refusal has no source.
    #[test]
    fn refusal_span_is_the_refused_bytes() {
        let source = "let \u{1d49c}: T = 1;\nenum E {}\n";
        let error = strip_error(source);
        let enum_start = source.find("enum").expect("the source holds an enum");
        assert_eq!(
            error.span().map(Span::range),
            Some(enum_start..enum_start + "enum E {}".len())
        );
        assert_eq!(
            error.span().expect("a refusal has a span").text(source),
            "enum E {}"
        );
        assert!(std::error::Error::source(&error).is_none());
    }

    /// A parse error's span is the inner [`Error`](tsv_lang::Error)'s own, and the variant is
    /// transparent: its `source()` is the inner error's (none), not the inner error, so a
    /// chain printer never prints the message twice.
    #[test]
    fn parse_error_span_and_source_are_the_inner_errors() {
        let source = "let \u{1d49c} = ;\n";
        let error = strip_error(source);
        let StripError::Parse(parse) = &error else {
            panic!("expected a parse error: {error:?}");
        };
        let span = error.span().expect("a syntax error has a point");
        assert_eq!(Some(span), parse.span());
        assert_eq!(span.start, span.end);
        assert_eq!(&source[span.range().start..], ";\n");
        assert!(std::error::Error::source(parse).is_none());
        assert!(std::error::Error::source(&error).is_none());
        assert_eq!(error.to_string(), parse.to_string());
    }

    #[test]
    fn parse_error_message_is_the_parse_errors_own() {
        let source = "let = ;\n";
        let error = strip_error(source);
        let StripError::Parse(parse) = &error else {
            panic!("expected a parse error: {error:?}");
        };
        assert_eq!(format!("{error:#}"), format!("{parse:#}"));
        assert_eq!(error.to_report(), parse.to_report());
        // the parse error's own one line, the full text's first
        assert_eq!(error.message(), parse.message());
        assert_eq!(
            format!("{error:#}").lines().next(),
            Some(error.message().as_str())
        );
        assert_eq!(
            error.to_report().expect("a syntax error reports").message,
            error.message()
        );
    }

    fn stripped(source: &str) -> String {
        match strip(source) {
            Ok(stripped) => stripped.code,
            Err(error) => panic!("expected {source:?} to strip: {error:#}"),
        }
    }

    /// The rendered parse error the strip reports for `source`, and the one the parse at
    /// `goal` reports, which it must be.
    fn parse_errors(source: &str, goal: crate::Goal) -> (String, String) {
        let StripError::Parse(stripped) = strip_error(source) else {
            panic!("expected a parse error for {source:?}");
        };
        let Err(parsed) = crate::__private::parse_with_goal(source, goal) else {
            panic!("expected {source:?} to fail at {goal:?}");
        };
        (stripped.to_string(), parsed.to_string())
    }

    /// With no goal named, a source the module grammar rejects is retried as a script, as
    /// the format path's parse retries it: a legacy sloppy script strips. Each expected
    /// output is ts-blank-space's, byte for byte.
    #[test]
    fn an_unset_goal_retries_a_failed_module_parse_as_a_script() {
        for (source, code) in [
            (
                "fs.chmodSync(p as string, 0755);\n",
                "fs.chmodSync(p          , 0755);\n",
            ),
            ("with (o as any) { x; }\n", "with (o       ) { x; }\n"),
            ("var await: number = 1;\n", "var await         = 1;\n"),
            ("let n = 08 as number;\n", "let n = 08          ;\n"),
            (
                "module.exports = function (mode: number = 0644) { return mode; };\n",
                "module.exports = function (mode         = 0644) { return mode; };\n",
            ),
            // the script's own hazard sites take the same `;` the module's do
            (
                "var await: any;\nawait\ntype T = 1\n(z)\n",
                "var await     ;\nawait\n;         \n(z)\n",
            ),
        ] {
            assert_eq!(stripped(source), code, "{source:?}");
        }
    }

    /// A decorated static block keeps its decorators, as any member's, and their type
    /// arguments blank; the output is ts-blank-space's, byte for byte.
    #[test]
    fn a_static_block_decorator_blanks_its_type_arguments() {
        assert_eq!(
            stripped("class A { @a<T>() static {} }\n"),
            "class A { @a   () static {} }\n"
        );
    }

    /// A parameter decorator stays, as Node's `module.stripTypeScriptTypes` keeps it, and
    /// its type arguments blank — on a rest parameter as on any other.
    #[test]
    fn a_parameter_decorator_blanks_its_type_arguments() {
        assert_eq!(
            stripped("class A { m(@d<T>() a: T, @d<T>() ...b: T[]) {} }\n"),
            "class A { m(@d   () a   , @d   () ...b     ) {} }\n"
        );
    }

    /// A `with` body is a lone statement body like an `if`'s: a statement blanked whole
    /// there becomes `;`, so the statement after it cannot become the body. An overload
    /// signature cannot stand there: the parser refuses a function declaration as a lone
    /// body, so the strip reports the parse error.
    #[test]
    fn a_with_body_blanked_whole_becomes_an_empty_statement() {
        assert_eq!(
            stripped("with (o) type T = 1;\nf();\n"),
            "with (o) ;          \nf();\n"
        );
        assert!(matches!(
            strip("with (o) function f(): void;\nf();\n"),
            Err(StripError::Parse(_))
        ));
    }

    /// An `abstract` class as the lone body of an `if` / `else`, a loop or a `with` (a
    /// script's, through the unset goal's retry) is refused over its `abstract` keyword:
    /// blanking the keyword would leave a class declaration as the body.
    #[test]
    fn an_abstract_class_as_a_lone_body_is_refused() {
        for source in [
            "if (a) abstract class C {}\n",
            "if (a) ;\nelse abstract class C {}\n",
            "if (a) if (b) abstract class C {}\n",
            "while (a) abstract class C {}\n",
            "do abstract class C {} while (a);\n",
            "for (;;) abstract class C {}\n",
            "for (x in y) abstract class C {}\n",
            "for (x of y) abstract class C {}\n",
            "with (o) abstract class C {}\n",
            "if (a) @d /* abstract */ abstract class C<T> extends B<T> {}\n",
            "if (a) @abstract abstract class C {}\n",
            "l: abstract class C {}\n",
            "l: m: abstract class C {}\n",
            "if (a) l: abstract class C {}\n",
            "l: @d abstract class C {}\n",
        ] {
            let error = strip_error(source);
            let StripError::Refused { construct, .. } = &error else {
                panic!("expected a refusal for {source:?}: {error:#}");
            };
            assert_eq!(
                *construct,
                StripRefusedConstruct::AbstractClassBody,
                "{source:?}"
            );
            let keyword = source.find("abstract class").expect("the source holds one");
            assert_eq!(
                error.span().map(Span::range),
                Some(keyword..keyword + "abstract".len()),
                "{source:?}"
            );
            assert_eq!(
                error.message(),
                "cannot strip an abstract class as a statement body"
            );
        }
    }

    /// The refusal is only the lone body's: a `declare abstract class` there blanks whole to
    /// an empty statement, and an abstract class in a statement list strips; a refusal
    /// starting before the keyword, in a decorator or the `if`'s test, is the one reported.
    #[test]
    fn an_abstract_class_strips_outside_a_lone_body() {
        for (source, code) in [
            (
                "if (a) declare abstract class C {}\n",
                "if (a) ;                          \n",
            ),
            ("abstract class C {}\n", "         class C {}\n"),
            (
                "@abstract abstract class C {}\n",
                "@abstract          class C {}\n",
            ),
            ("{ abstract class C {} }\n", "{          class C {} }\n"),
            (
                "if (a) { abstract class C {} }\n",
                "if (a) {          class C {} }\n",
            ),
            (
                "export abstract class C {}\n",
                "export          class C {}\n",
            ),
            (
                "switch (a) { case 1: abstract class C {} }\n",
                "switch (a) { case 1:          class C {} }\n",
            ),
            (
                "if (a) abstract\nclass C {}\n",
                "if (a) abstract\nclass C {}\n",
            ),
            (
                "l: declare abstract class C {}\n",
                "l: ;                          \n",
            ),
            (
                "l: { abstract class C {} }\n",
                "l: {          class C {} }\n",
            ),
        ] {
            assert_eq!(stripped(source), code, "{source:?}");
        }
        for source in [
            "if (a) @d(<T>x) abstract class C {}\n",
            "if (<T>a) abstract class C {}\n",
        ] {
            assert!(
                matches!(
                    strip_error(source),
                    StripError::Refused {
                        construct: StripRefusedConstruct::TypeAssertion,
                        ..
                    }
                ),
                "{source:?}"
            );
        }
    }

    /// When both grammars reject the source, the error is the one the format path's
    /// fallback reports: the script attempt's when it reached further without dying on a
    /// module-only construct — a broken sloppy script's own typo, not the `with` the retry
    /// admits — and otherwise the module attempt's.
    #[test]
    fn a_failed_retry_reports_the_attempt_the_source_was_written_for() {
        let (stripped, script) = parse_errors("with (o) {}\nlet = ;\n", crate::Goal::Script);
        assert_eq!(stripped, script, "the sloppy script's typo");
        // a goal gate proves a module: its error is the file's own, though it sits first
        let (stripped, module) =
            parse_errors("let x: number = 0755;\nexport {};\n", crate::Goal::Module);
        assert_eq!(stripped, module, "the module's legacy octal");
        let (stripped, module) = parse_errors(
            "import type { A } from 'a';\nlet x: A = 0755;\n",
            crate::Goal::Module,
        );
        assert_eq!(stripped, module, "a type-only import is a goal gate too");
        // a script with a `"use strict"` prologue is strict at either goal: a tie, the module's
        let (stripped, module) = parse_errors(
            "\"use strict\"; let x: number = 010;\n",
            crate::Goal::Module,
        );
        assert_eq!(stripped, module, "a strict script");
    }

    /// Control: the retry runs on a module-parse failure alone, so a module-valid source
    /// strips as the module it is — a top-level `await` stays an expression.
    #[test]
    fn a_module_valid_source_is_never_read_as_a_script() {
        assert_eq!(stripped("await f() as T;\n"), "await f()     ;\n");
        assert_eq!(
            stripped("let x: number = 1;\nexport { x };\n"),
            "let x         = 1;\nexport { x };\n"
        );
    }

    /// A chain of links — members, calls, `new`, tagged templates, `!`, instantiations,
    /// `as` / `satisfies` — blanks each link's TypeScript, its operand's and its arguments',
    /// and a statement-final assertion inside one takes its `;`.
    #[test]
    fn a_chain_blanks_every_links_typescript() {
        for (source, code) in [
            (
                "x = new a.b<T>(c satisfies D)!.e;\n",
                "x = new a.b   (c            ) .e;\n",
            ),
            ("x = a!.b![\"c\"]!(d!)!;\n", "x = a .b [\"c\"] (d ) ;\n"),
            (
                "x = a<T>`q`.b<U>`r${c as D}`;\n",
                "x = a   `q`.b   `r${c     }`;\n",
            ),
            (
                "x = a.b<T>(c)<U>(d).e as F as G;\n",
                "x = a.b   (c)   (d).e          ;\n",
            ),
            (
                "x = (a as T).b(c!)?.d<E>?.(f as G);\n",
                "x = (a     ).b(c )?.d   ?.(f     );\n",
            ),
            ("x = f<T>;\n", "x = f   ;\n"),
            ("y = a.b as T\n[1].c\n", "y = a.b;    \n[1].c\n"),
            (
                "class C { p = a.b as T\n[k]: number = 1 }\n",
                "class C { p = a.b;    \n[k]         = 1 }\n",
            ),
        ] {
            assert_eq!(stripped(source), code, "{source:?}");
        }
    }

    /// The same chains under twenty more links, past the links a recursion walks
    /// (`CHAIN_FRAMES` in `walk.rs`): their links are walked by the chain loop, which blanks
    /// them as the recursion does.
    #[test]
    fn a_chain_past_the_recursion_blanks_as_the_recursion_does() {
        let links = ".z".repeat(20);
        for (chain, code) in [
            (
                "new a.b<T>(c satisfies D)!.e",
                "new a.b   (c            ) .e",
            ),
            ("a!.b![\"c\"]!(d!)!", "a .b [\"c\"] (d ) "),
            ("a<T>`q`.b<U>`r${c as D}`", "a   `q`.b   `r${c     }`"),
            (
                "(a.b<T>(c)<U>(d).e as F as G)",
                "(a.b   (c)   (d).e          )",
            ),
            (
                "(a as T).b(c!)?.d<E>?.(f as G)",
                "(a     ).b(c )?.d   ?.(f     )",
            ),
            ("a[b as K]!.c", "a[b     ] .c"),
            ("(a satisfies T).b", "(a            ).b"),
        ] {
            let source = format!("x = {chain}{links};\n");
            assert_eq!(
                stripped(&source),
                format!("x = {code}{links};\n"),
                "{source:?}"
            );
        }
    }

    /// An assertion's grouping check runs before its operand is walked, so a refusal inside
    /// the operand starting where the assertion does is not the one reported: the
    /// assertion's is, over its whole span. On the recursion path: a chain past
    /// `CHAIN_FRAMES` holds no assertion a binary operator follows, so none of its
    /// assertions regroups.
    #[test]
    fn a_chain_assertion_is_refused_before_its_operand_is_walked() {
        let source = "x = <T>a + b as U * c;\n";
        let error = strip_error(source);
        let StripError::Refused { construct, .. } = &error else {
            panic!("expected a refusal");
        };
        assert_eq!(*construct, StripRefusedConstruct::AssertionGrouping);
        assert_eq!(
            error.span().expect("a refusal has a span").text(source),
            "<T>a + b as U"
        );
    }

    /// A chain over a thousand links long strips on a small stack: its links cost heap, not
    /// a frame each.
    #[test]
    fn a_long_chain_strips_without_a_frame_per_link() {
        let source = format!("x = a{}{};\n", ".b!".repeat(1000), " as T".repeat(100));
        let stripped = std::thread::Builder::new()
            .stack_size(256 << 10)
            .spawn(move || {
                strip(&source)
                    .map(|stripped| stripped.code)
                    .map_err(|error| format!("{error:#}"))
            })
            .expect("spawn")
            .join()
            .expect("the strip ran");
        let expected = format!("x = a{}{};\n", ".b ".repeat(1000), " ".repeat(500));
        assert_eq!(stripped, Ok(expected));
    }

    #[test]
    fn every_construct_has_a_snake_case_name() {
        for (construct, name) in [
            (StripRefusedConstruct::Enum, "enum"),
            (StripRefusedConstruct::ValueNamespace, "value_namespace"),
            (
                StripRefusedConstruct::ParameterProperty,
                "parameter_property",
            ),
            (StripRefusedConstruct::ImportEquals, "import_equals"),
            (StripRefusedConstruct::ExportEquals, "export_equals"),
            (StripRefusedConstruct::TypeAssertion, "type_assertion"),
            (
                StripRefusedConstruct::AssertionGrouping,
                "assertion_grouping",
            ),
            (
                StripRefusedConstruct::AbstractClassBody,
                "abstract_class_body",
            ),
        ] {
            assert_eq!(construct.as_str(), name);
            assert!(!construct.description().is_empty());
        }
    }
}
