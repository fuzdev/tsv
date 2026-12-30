//! WebAssembly bindings for tsv.
//!
//! Three builds from four features:
//! - default (`@fuzdev/tsv-wasm`): everything — `format_*`, the parse exports, the type
//!   strip (`strip_typescript`, the `strip` feature) and the import records
//!   (`parse_imports_typescript` / `parse_imports_svelte`, the `imports` feature); no
//!   subset build enables either of the last two.
//! - `--no-default-features --features format` (`@fuzdev/tsv-format-wasm`):
//!   `format_*` exports only.
//! - `--no-default-features --features parse` (`@fuzdev/tsv-parse-wasm`):
//!   `parse_tape_*`, over the language crates' wire writers' tape copies; the printers drop
//!   out at link time.
//!
//! The `bench` feature adds the benchmark-only `parse_internal_*` exports (parse, hand JS
//! nothing) to a build — the bench's own `pkg/all/deno` and `pkg/all/nodejs`, never a
//! published package.
//!
//! The AST crosses the JS boundary as the tape (`parse_tape_*`, `docs/tape_format.md`): the
//! span-only wire every binding emits, written by the language crate's wire writer straight into
//! words in this instance's memory and handed to the host as a view, which the npm facade
//! decodes into objects. No export emits the JSON wire, so the writers' JSON copies drop out at
//! link time; the CLI, the C FFI and the Rust API keep it.
//!
//! Every export is flat, `(source, source_type?, dialect?)` (the strip takes no dialect), and
//! RETURNS a failure the source causes (a parse failure, a refusal) as `{ok: false, error}` in its
//! product's place ([`failure_result`]) — only an argument refusal, the size cap or an internal
//! failure throws (a WASM trap is the engine's own). The published packages wrap them in a
//! hand-written JS facade (`npm/api.js`, shared with the native `@fuzdev/tsv`) that owns the
//! options bag, its errors, and the `{locations: true}` sugar.

use wasm_bindgen::prelude::*;

// The per-thread reusable doc arena lives in `tsv_lang` (`tsv_lang::doc::arena::with_doc_arena`,
// reached through `tsv_binding`'s `parse_format!`), shared with the native bindings. WASM is
// single-threaded, so the thread-local is effectively a module static: the arena's
// capacity is retained across calls and `reset()` rewinds it, removing the per-call
// `DocArena` allocation (the documented WASM-format allocation-count lever). Soundness
// matches the native bindings — the doc is fully consumed into an owned return value before
// the next call's `reset()`, and the helper parks its arena outside the thread-local while
// it is in use, so a trap here leaves a callable instance (see the arena module's §Abort
// safety — this is the target that made it necessary).
// The goal-axis macros and every export body (`parse_tape!`, `parse_internal!`,
// `parse_format!`, `parse_imports_json!`) come from `tsv_binding`, so the bindings
// share ONE definition of which languages have a goal and of what each export does,
// rather than hand-synced copies.
#[cfg(feature = "_internal_exports")]
use tsv_binding::Family;
#[cfg(any(feature = "parse", feature = "format"))]
use tsv_binding::goal_allowed;
#[cfg(feature = "format")]
use tsv_binding::parse_format;
#[cfg(feature = "imports")]
use tsv_binding::parse_imports_json;
#[cfg(feature = "bench")]
use tsv_binding::parse_internal;
#[cfg(feature = "parse")]
use tsv_binding::parse_tape;
#[cfg(any(feature = "parse", feature = "format", feature = "imports"))]
use tsv_ts::__private::Reading;
#[cfg(any(feature = "parse", feature = "format", feature = "imports"))]
use tsv_ts::Dialect;

// The one parse-error type, shared by every language crate: each re-exports
// `tsv_lang::Error` (and the `ErrorReport` its `to_report` returns, whose span is two
// `WirePoint`s), so the shared error helpers below take a Svelte or CSS failure as readily as
// a TypeScript one. Named through `tsv_ts`, as the language surface spells it; this crate's
// own `tsv_lang` edge serves the wasm32 layout pins alone (`layout`).
#[cfg(feature = "_internal_exports")]
use tsv_ts::Error;

// WASM global allocator: talc replaces std's default dlmalloc on wasm32. The
// format path is allocation-heavy (doc IR, output string, memo vecs) and
// dlmalloc's grow/memcpy behavior is the measured allocation wall there; talc
// is a pure-Rust no_std allocator tuned for WebAssembly. The `WasmGrowAndExtend`
// source (talc's default since 5.1, named here so a default flip can't move it;
// vs `WasmGrowAndClaim`) extends one contiguous heap on
// `memory.grow` instead of claiming fragmented new ones — it holds the
// long-lived reset()-reuse instance's linear-memory high-water at dlmalloc
// parity, where the claim-source fragments it. Single-threaded WASM only
// (`TalcSyncCell::new_wasm` panics under atomics, which tsv never builds
// with); native builds keep the system allocator via the target gate.
#[cfg(target_arch = "wasm32")]
#[global_allocator]
static ALLOCATOR: talc::cell::TalcSyncCell<talc::wasm::WasmGrowAndExtend, talc::wasm::WasmBinning> =
    talc::cell::TalcSyncCell::new_wasm(talc::wasm::WasmGrowAndExtend::new());

// Panic reporting. The shipped profile is `panic = "abort"`, so a panic
// compiles to a WASM trap: the host sees a bare `RuntimeError: unreachable`
// with no message, no location, and nothing to report upstream — and with
// `strip = true` there is no symbol to recover it from either. `std` still runs
// the panic hook before aborting, which is the one place the message is still
// in hand, so the hook forwards it to `console.error`. Purely diagnostic: the
// call still traps, and the instance stays callable afterwards because the
// arena helpers park (see the doc-arena note above).
//
// A stack overflow is the exception, and no hook runs for it. The target puts the
// 1 MiB shadow stack first in linear memory (`--stack-first`), so an overflow walks
// off address 0 into `memory access out of bounds` rather than quietly over the data
// segments; and a trap does not restore `__stack_pointer`, a plain mutable global, so
// every later call on the instance throws too. The npm glue's `reinstantiate()`
// (`scripts/patch_npm_package.ts`) is the way out.
//
// `console.error` is declared directly rather than pulled from `web_sys` /
// `console_error_panic_hook`: the binding is three lines, and `console` lives in
// `web_sys` (not the `js-sys` the parse exports use), so either would be a new
// dependency on every package for those three lines.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console, js_name = error)]
    fn console_error(message: &str);
}

/// Forward panic messages to `console.error` before the trap swallows them.
///
/// wasm-bindgen runs this once at module init.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| console_error(&info.to_string())));
}

/// An argument refusal or an internal failure - a source type the export cannot take, a source over
/// the size cap - as a plain JS `Error` carrying `message`.
fn err(message: impl ToString) -> JsValue {
    JsError::new(&message.to_string()).into()
}

// The plain JS objects a failure is RETURNED as — `{ok: false, error}`, the error
// `{kind, construct?, message, frame, start, end, loc: {start: {line, column}, end: {…}}}`.
// Declared by hand rather than taken from `js_sys::Object` / `Reflect`: the format-only build
// carries no `js-sys`, and a constructor and a few setters are all this needs (the
// `console_error` binding above is the same trade). Each setter writes a plain data property,
// so the key order is the order the setters run in.
#[cfg(feature = "_internal_exports")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = Object)]
    type PlainObject;

    #[wasm_bindgen(constructor, js_class = "Object")]
    fn new() -> PlainObject;

    #[wasm_bindgen(method, setter)]
    fn set_ok(this: &PlainObject, value: bool);

    #[wasm_bindgen(method, setter)]
    fn set_error(this: &PlainObject, value: &PlainObject);

    #[wasm_bindgen(method, setter)]
    fn set_kind(this: &PlainObject, value: &str);

    #[cfg(feature = "strip")]
    #[wasm_bindgen(method, setter)]
    fn set_construct(this: &PlainObject, value: &str);

    #[wasm_bindgen(method, setter)]
    fn set_message(this: &PlainObject, value: &str);

    #[wasm_bindgen(method, setter)]
    fn set_frame(this: &PlainObject, value: &str);

    #[wasm_bindgen(method, setter)]
    fn set_start(this: &PlainObject, value: u32);

    #[wasm_bindgen(method, setter)]
    fn set_end(this: &PlainObject, value: u32);

    #[wasm_bindgen(method, setter)]
    fn set_loc(this: &PlainObject, value: &PlainObject);

    #[wasm_bindgen(method, setter = start)]
    fn set_start_position(this: &PlainObject, value: &PlainObject);

    #[wasm_bindgen(method, setter = end)]
    fn set_end_position(this: &PlainObject, value: &PlainObject);

    #[wasm_bindgen(method, setter)]
    fn set_line(this: &PlainObject, value: u32);

    #[wasm_bindgen(method, setter)]
    fn set_column(this: &PlainObject, value: u32);
}

/// How an export ends that did not produce its product: a failure it RETURNS (the source's
/// own - a parse failure, a refusal), or an error it THROWS (an argument the raw export
/// refuses, a source over the size cap).
#[cfg(feature = "_internal_exports")]
enum Failure {
    /// The `{ok: false, error}` result ([`failure_result`]).
    Returned(JsValue),
    /// A plain JS `Error` ([`err`]).
    Thrown(JsValue),
}

#[cfg(feature = "_internal_exports")]
impl Failure {
    /// The export's return value: a returned failure is the `Ok` value beside the product,
    /// a thrown one the `Err` wasm-bindgen throws.
    fn into_return(self) -> Result<JsValue, JsValue> {
        match self {
            Failure::Returned(result) => Ok(result),
            Failure::Thrown(error) => Err(error),
        }
    }
}

/// A parse error as the export ends on it: every pointed error RETURNED as
/// `{ok: false, error}`, its `kind` named from `Error::to_report`'s by
/// `tsv_binding::failure_kind` (`'parse'` for a syntax error, `'too_deep'` for a source past the
/// depth limits, `'refused'` for a format's refusal of a source that parses) - and a
/// positionless one (a source over the size cap) thrown as a plain `Error`.
#[cfg(feature = "_internal_exports")]
fn parse_failure(e: &Error) -> Failure {
    match e.to_report() {
        Some(report) => Failure::Returned(failure_result(
            tsv_binding::failure_kind(report.kind),
            None,
            &report,
        )),
        None => Failure::Thrown(err(format!("{e:#}"))),
    }
}

/// The `{ok: false, error}` result a failure is returned as, its `error` a plain object
/// with own `kind`, `construct` (a strip refusal's alone), `message` (the report's), `frame`,
/// `start`, `end` and `loc: {start: {line, column}, end: {line, column}}` - the span in the
/// document's wire coordinates, shaped as a wire node's. The npm facade (`npm/api.js`'s
/// `read_failure`) checks this shape and hands the caller a copy of it, key for key, so the
/// shape is its contract, shared with `tsv_napi`.
#[cfg(feature = "_internal_exports")]
fn failure_result(kind: &str, construct: Option<&str>, report: &tsv_ts::ErrorReport) -> JsValue {
    let error = PlainObject::new();
    error.set_kind(kind);
    #[cfg(feature = "strip")]
    if let Some(construct) = construct {
        error.set_construct(construct);
    }
    #[cfg(not(feature = "strip"))]
    let _ = construct;
    error.set_message(&report.message);
    error.set_frame(&report.frame);
    error.set_start(report.start.offset);
    error.set_end(report.end.offset);
    let loc = PlainObject::new();
    loc.set_start_position(&position(report.start));
    loc.set_end_position(&position(report.end));
    error.set_loc(&loc);
    let result = PlainObject::new();
    result.set_ok(false);
    result.set_error(&error);
    result.into()
}

/// A point's `{line, column}`, the wire's `Position`.
#[cfg(feature = "_internal_exports")]
fn position(point: tsv_ts::WirePoint) -> PlainObject {
    let position = PlainObject::new();
    position.set_line(point.line);
    position.set_column(point.column);
    position
}

/// Strip the types from TypeScript `source` (`tsv_ts::__private::strip_into`): the JS, every
/// type-only range blanked to whitespace so every surviving character keeps its line and
/// UTF-16 column. The source type is read as `format_typescript` reads it: omitted, the
/// module grammar retried as a script; set, exact.
///
/// Returns the JS string, or `{ok: false, error}` ([`failure_result`]): a source that does
/// not parse as every parse export returns one (`kind` `'parse'`, or `'too_deep'` past the
/// depth limits), and TypeScript the strip refuses as `kind` `'refused'` with its `construct`
/// (the construct's snake_case name) and the refused span. A source over the size cap throws.
#[cfg(feature = "strip")]
#[wasm_bindgen]
pub fn strip_typescript(source: &str, source_type: JsValue) -> Result<JsValue, JsValue> {
    let goal = wasm_source_type(TextArg::read(&source_type), true, Family::Strip).map_err(err)?;
    tsv_ts::__private::with_stores(|stores| {
        match tsv_ts::__private::strip_into(source, goal, stores) {
            Ok(stripped) => Ok(JsValue::from_str(&stripped.code)),
            Err(tsv_ts::StripError::Parse(e)) => parse_failure(&e).into_return(),
            // a refusal always reports; the `None` arm is unreachable, thrown with its message
            Err(tsv_ts::StripError::Refused {
                construct, error, ..
            }) => match error.to_report() {
                // the refusal's own report is `ErrorKind::Refusal`: `'refused'`
                Some(report) => Ok(failure_result(
                    tsv_binding::failure_kind(report.kind),
                    Some(construct.as_str()),
                    &report,
                )),
                None => Err(err(format!("{error:#}"))),
            },
            // `StripError` is `#[non_exhaustive]`: a failure this binding does not know yet is
            // thrown with its message rather than given a `kind` the facade does not declare
            Err(other) => Err(err(format!("{other:#}"))),
        }
    })
}

/// The import records of TypeScript `source` (`tsv_ts::parse_imports`), as a JSON string
/// for the facade to `JSON.parse`: `{hasModuleSyntax, imports}`, every offset a UTF-16 code
/// unit (`tsv_ts::__private::write_imports_json_string`). The source type is read as
/// `strip_typescript` reads it: omitted, the module grammar retried as a script; set, exact.
/// The dialect is `format_typescript`'s.
///
/// Returns the JSON string, or `{ok: false, error}` ([`failure_result`]) for a source that
/// does not parse, as every parse export returns one. A source over the size cap throws.
#[cfg(feature = "imports")]
#[wasm_bindgen]
pub fn parse_imports_typescript(
    source: &str,
    source_type: JsValue,
    dialect: JsValue,
) -> Result<JsValue, JsValue> {
    let reading = wasm_reading(
        TextArg::read(&source_type),
        TextArg::read(&dialect),
        true,
        Family::Imports,
    )
    .map_err(err)?;
    // One JSON string rather than objects built here: those would cost a property set per
    // field across the boundary, measured slower than the string plus the facade's `JSON.parse`.
    match parse_imports_json!(goal, tsv_ts, source, reading, |e| parse_failure(&e)) {
        Ok(json) => Ok(JsValue::from_str(&json)),
        Err(failure) => failure.into_return(),
    }
}

/// The import records of a Svelte component (`tsv_svelte::parse_imports`) - both scripts,
/// in source order, their offsets in Svelte's wire coordinates (a leading BOM elided) - as
/// `parse_imports_typescript` returns them. A source type is refused, since Svelte hard-wires
/// `Module`, and so is a dialect.
#[cfg(feature = "imports")]
#[wasm_bindgen]
pub fn parse_imports_svelte(
    source: &str,
    source_type: JsValue,
    dialect: JsValue,
) -> Result<JsValue, JsValue> {
    let reading = wasm_reading(
        TextArg::read(&source_type),
        TextArg::read(&dialect),
        false,
        Family::Imports,
    )
    .map_err(err)?;
    match parse_imports_json!(nogoal, tsv_svelte, source, reading, |e| {
        parse_failure(&e)
    }) {
        Ok(json) => Ok(JsValue::from_str(&json)),
        Err(failure) => failure.into_return(),
    }
}

/// The hierarchical, git-faithful matcher for tsv's discovery ignore files, wrapping
/// `tsv_ignore::IgnoreStack`. Built up by the caller from a repo's `.gitignore` files plus
/// one override file per directory (`.formatignore`, or a `.prettierignore` where no sibling
/// `.formatignore` shadows it), pushed shallowest-first, then queried per path - for the
/// raw ignore status (`is_ignored`) and for the discovery verdicts and warning strings it
/// delegates to `tsv_discover` (`classify_dir`, `should_format_file`, `is_path_pruned`,
/// `excluded_argument_warning`, ...). Exposed so every JS surface (`npm/cli.js`, the VS Code
/// extension) shares the exact same matcher **and** prune decision as the native CLI:
/// agreement by construction. Format-capable builds only: discovery exists to feed the
/// formatter.
///
/// The N-API twin (`tsv_napi`'s `IgnoreStack`) mirrors it - same method names, argument
/// order and return shapes - so `npm/cli.js` drives either package's copy unchanged. The two
/// agree on every call the declared types admit; argument checking past them is each
/// engine's own (no facade reads this class's arguments), so a wrong-typed argument is
/// refused or coerced differently by each. Built only into `@fuzdev/tsv-format-wasm` and
/// `@fuzdev/tsv-wasm`; the parse-only package omits it.
#[cfg(feature = "format")]
#[wasm_bindgen]
pub struct IgnoreStack {
    inner: tsv_ignore::IgnoreStack,
}

#[cfg(feature = "format")]
#[wasm_bindgen]
impl IgnoreStack {
    /// An empty stack (ignores nothing until layers are added).
    #[wasm_bindgen(constructor)]
    #[expect(clippy::new_without_default)] // wasm-bindgen exports the constructor
    pub fn new() -> IgnoreStack {
        IgnoreStack {
            inner: tsv_ignore::IgnoreStack::new(),
        }
    }

    /// Push one directory's `.gitignore`. `anchor` is the directory relative to
    /// the format root, `/`-separated (`""` = the root). Push shallowest-first.
    pub fn push_gitignore(&mut self, anchor: &str, content: &str) {
        self.inner.push_gitignore(anchor, content);
    }

    /// Pop the most recently pushed `.gitignore` layer (a traversal unwinding
    /// out of a directory).
    pub fn pop_gitignore(&mut self) {
        self.inner.pop_gitignore();
    }

    /// Push one directory's `.formatignore` as an override layer, applied after every
    /// `.gitignore`. `anchor` is the directory relative to the format root (`""` = root).
    pub fn push_formatignore(&mut self, anchor: &str, content: &str) {
        self.inner.push_formatignore(anchor, content);
    }

    /// Push one directory's `.prettierignore` as an override layer - the file read, inside a
    /// repo, in a directory with no `.formatignore`. Matched exactly as a `.formatignore`
    /// layer is; what differs is the file a warning about one of its rules names.
    pub fn push_prettierignore(&mut self, anchor: &str, content: &str) {
        self.inner.push_prettierignore(anchor, content);
    }

    /// Pop the most recently pushed override layer (a traversal unwinding out of a
    /// directory).
    pub fn pop_override(&mut self) {
        self.inner.pop_override();
    }

    /// Whether `path` (relative to the format root, `/`-separated) is ignored;
    /// `is_dir` marks directories so trailing-`/` patterns apply - a symbolic link is
    /// not one, whatever it points at, as git reads one.
    pub fn is_ignored(&self, path: &str, is_dir: bool) -> bool {
        self.inner
            .is_ignored(path, tsv_ignore::PathKind::from_is_dir(is_dir))
    }

    /// The discovery verdict for one child **directory**, delegating to
    /// `tsv_discover::classify_dir` - the safety-net / build-output-heuristic / matcher
    /// decision shared with the native CLI - as its tag (`DirVerdict::as_tag`):
    /// `"descend"`, `"prune"`, or `"prune_warn"`. `child_rel` is the directory's
    /// format-root-relative `/`-separated path (its last segment the name), and
    /// `heuristic_active` is true while no `.gitignore` governs this level. On
    /// `"prune_warn"` the caller fetches the message via
    /// [`shadow_warning`](IgnoreStack::shadow_warning).
    ///
    /// A string tag rather than an enum or a returned struct: it allocates no JS object on
    /// the common descend path, and both packages' declarations name the three tags, so
    /// the two type-check interchangeably.
    #[wasm_bindgen(unchecked_return_type = "'descend' | 'prune' | 'prune_warn'")]
    pub fn classify_dir(&self, child_rel: &str, heuristic_active: bool) -> String {
        tsv_discover::classify_dir(
            child_rel,
            tsv_discover::BuildOutputHeuristic::from_active(heuristic_active),
            &self.inner,
        )
        .as_tag()
        .to_string()
    }

    /// Whether a child **file** should be formatted (a formattable extension and
    /// not ignored), delegating to `tsv_discover::should_format_file`. `child_rel` is
    /// the file's format-root-relative `/`-separated path (its last segment the name).
    pub fn should_format_file(&self, child_rel: &str) -> bool {
        tsv_discover::should_format_file(child_rel, &self.inner)
    }

    /// Whether `rel` (a format-root-relative file path) is skipped because some
    /// ancestor directory would be pruned by discovery - the safety nets, the
    /// build-output heuristic, or the matcher - delegating to
    /// `tsv_discover::is_path_pruned`. A per-file companion to `classify_dir` for a
    /// consumer with no top-down traversal: it reconstructs each ancestor's
    /// `heuristic_active` from this stack's own pushed `.gitignore` anchors, so it
    /// takes no extra arguments. Pair with `is_ignored(rel, false)` for the
    /// file-level match.
    pub fn is_path_pruned(&self, rel: &str) -> bool {
        tsv_discover::is_path_pruned(rel, &self.inner)
    }

    /// The shadow warning a walk raises on the way down to `rel` (a format-root-relative
    /// file path), delegating to `tsv_discover::path_shadow_warning`: `shadow_warning`'s
    /// text for the first ancestor directory `is_path_pruned` stops at, when it was pruned
    /// (by the build-output heuristic or by an ignore rule) under an override-layer
    /// re-include; `undefined` (the JS view of `None`) otherwise. The per-file companion to `classify_dir`'s `"prune_warn"` for a
    /// consumer with no top-down traversal. `loose_root` is the format root's display path
    /// outside a git repo (`undefined` inside one).
    pub fn path_shadow_warning(&self, rel: &str, loose_root: Option<String>) -> Option<String> {
        tsv_discover::path_shadow_warning(rel, loose_root.as_deref(), &self.inner)
    }

    /// The argument error for an explicitly named **file** whose extension tsv
    /// doesn't format, delegating to `tsv_discover::unsupported_extension_error`.
    /// Returns `undefined` (the JS view of `None`) when the extension is
    /// formattable. A method (not a free function) so it rides the `IgnoreStack`
    /// class re-export through the package facade; the receiver is unused - an
    /// argument check runs before any matcher exists. Single source of truth with
    /// the native CLI, including the rendered extension list, so `npm/cli.js`
    /// never hand-mirrors `FORMATTABLE_EXTENSIONS`.
    pub fn unsupported_extension_error(&self, path: &str) -> Option<String> {
        tsv_discover::unsupported_extension_error(path)
    }

    /// The shadow warning text for a pruned directory `dir` (format-root relative), pruned
    /// by the build-output heuristic or by an ignore rule (the text says which),
    /// delegating to `tsv_discover::shadow_warning`; `undefined` (the JS view of `None`)
    /// when no override-layer re-include is written under `dir`. The text names the file holding that rule, which it reads from this stack.
    /// `loose_root` is the format root's display path outside a git repo (`undefined`
    /// inside one). Single source of truth with the native CLI - the JS CLI never
    /// templates this string.
    pub fn shadow_warning(&self, dir: &str, loose_root: Option<String>) -> Option<String> {
        tsv_discover::shadow_warning(dir, loose_root.as_deref(), &self.inner)
    }

    /// The `.prettierignore`-outside-a-repo warning text for the target root `dir`
    /// (its display path), delegating to
    /// `tsv_discover::prettierignore_outside_repo_warning`. Returns `undefined`
    /// (the JS view of `None`) unless, outside a git repo, a target-root
    /// `.prettierignore` is present and unshadowed by a sibling `.formatignore`.
    /// A method (not a free function) so it rides the `IgnoreStack` class
    /// re-export through the package facade; the receiver is unused. The JS CLI
    /// calls this once at the target root and pushes any returned string into its
    /// warnings channel - single source of truth with the native CLI, never
    /// templated in JS.
    pub fn prettierignore_outside_repo_warning(
        &self,
        dir: &str,
        in_repo: bool,
        has_prettierignore: bool,
        has_formatignore: bool,
    ) -> Option<String> {
        tsv_discover::prettierignore_outside_repo_warning(
            dir,
            tsv_discover::DirIgnoreFiles {
                in_repo,
                formatignore: has_formatignore,
                prettierignore: has_prettierignore,
            },
        )
    }

    /// The heads-up when, inside a git repo, a directory holds both a
    /// `.formatignore` and a `.prettierignore` - the sibling `.formatignore`
    /// shadows the `.prettierignore`, so its rules go unread there. Thin wrapper
    /// over `tsv_discover::prettierignore_shadowed_warning`. Returns `undefined`
    /// (the JS view of `None`) unless both files are present inside a repo. A
    /// method (not a free function) so it rides the `IgnoreStack` class re-export;
    /// the receiver is unused. The JS CLI calls this per directory and pushes any
    /// returned string into its warnings channel - single source of truth with the
    /// native CLI, never templated in JS.
    pub fn prettierignore_shadowed_warning(
        &self,
        dir: &str,
        in_repo: bool,
        has_prettierignore: bool,
        has_formatignore: bool,
    ) -> Option<String> {
        tsv_discover::prettierignore_shadowed_warning(
            dir,
            tsv_discover::DirIgnoreFiles {
                in_repo,
                formatignore: has_formatignore,
                prettierignore: has_prettierignore,
            },
        )
    }

    /// The warning for an in-tree `.gitignore` that is a symbolic link - which git does
    /// not follow, so its rules are not applied - delegating to
    /// `tsv_discover::gitignore_symlink_warning`. `path` is the link's path. A method (not
    /// a free function) so it rides the `IgnoreStack` class re-export through the package
    /// facade; the receiver is unused. Single source of truth with the native CLI.
    pub fn gitignore_symlink_warning(&self, path: &str) -> String {
        tsv_discover::gitignore_symlink_warning(path)
    }

    /// The traversal error for a relative path argument, a directory root or a file, that the
    /// working directory cannot resolve (it was deleted), delegating to
    /// `tsv_discover::unresolvable_root_error`. A method so it rides the class re-export; the
    /// receiver is unused - the refusal comes before any matcher is assembled. Single source of
    /// truth with the native CLI.
    pub fn unresolvable_root_error(&self, root: &str) -> String {
        tsv_discover::unresolvable_root_error(root)
    }

    /// The warning for a path an argument named - a file, or a directory root - that an
    /// ignore file puts out of scope, delegating to
    /// `tsv_discover::excluded_argument_warning`; `undefined` (the JS view of `None`) when
    /// no rule excludes it, and for a named file a `.formatignore` or `.prettierignore`
    /// excludes, which is skipped quietly. Whether the path is in scope is
    /// `is_ignored(rel, is_dir)`. `display` is the argument as given, `rel` its
    /// format-root-relative path, `loose_root` the format root's display path outside a git
    /// repo (`undefined` inside one). Single source of truth with the native CLI - the JS
    /// CLI never templates this string.
    pub fn excluded_argument_warning(
        &self,
        display: &str,
        rel: &str,
        is_dir: bool,
        loose_root: Option<String>,
    ) -> Option<String> {
        tsv_discover::excluded_argument_warning(
            display,
            rel,
            tsv_ignore::PathKind::from_is_dir(is_dir),
            loose_root.as_deref(),
            &self.inner,
        )
    }
}

/// What a flat export's `source_type` or `dialect` argument held, read off the raw `JsValue`.
///
/// The argument is a `JsValue` rather than an `Option<String>` because wasm-bindgen's
/// release glue does not refuse a wrong-typed one: it coerces a number, a boolean or an
/// object to `""`, which then reads as `invalid sourceType ''` (and an array throws from
/// inside the glue, `arg.charCodeAt is not a function`). Read here, the type is named.
#[cfg(feature = "_internal_exports")]
#[derive(Debug, PartialEq, Eq)]
enum TextArg {
    /// Omitted, `undefined` or `null`.
    Unset,
    /// A string, not yet checked against the values the argument takes.
    Text(String),
    /// Any other value, by its kind (`typeof`, or `array`).
    Other(String),
}

#[cfg(feature = "_internal_exports")]
impl TextArg {
    fn read(value: &JsValue) -> Self {
        if value.is_null_or_undefined() {
            return Self::Unset;
        }
        if let Some(text) = value.as_string() {
            return Self::Text(text);
        }
        let kind = if value.is_array() {
            "array".to_owned()
        } else {
            value.js_typeof().as_string().unwrap_or_default()
        };
        Self::Other(kind)
    }

    /// The argument's text, or the refusal of a value that is not a string: `key` is the
    /// option it is spelled as, and `expected` its values.
    fn text(self, key: &str, expected: &str) -> Result<Option<String>, String> {
        match self {
            Self::Unset => Ok(None),
            Self::Text(text) => Ok(Some(text)),
            Self::Other(kind) => {
                let article = if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
                    "an"
                } else {
                    "a"
                };
                Err(format!(
                    "invalid {key}: expected a string ({expected}), got {article} {kind}"
                ))
            }
        }
    }
}

/// Decode the flat exports' optional `source_type` argument (`"script"` /
/// `"module"`); omitted, `undefined` or `null` stays **unset**.
///
/// The npm packages' facade (`npm/api.js`) validates its options bag before it calls
/// here, so this is the decoder a caller importing the raw wasm-bindgen module past
/// the facade meets - and it still refuses rather than defaulting: a value that is not
/// a string, by its kind (where N-API refuses at its own conversion); then, through
/// the decoder `tsv_napi` shares (`tsv_binding::decode_source_type`), a source type on a
/// language with no goal axis (Svelte hard-wires `Module`, CSS has none) - in the facade's
/// own words - and a value naming neither goal, in the decoder's own.
///
/// What an unset one means is the caller's: a parse reads it as `Module` (its wire's
/// `Program.sourceType` is a claim one settled grammar has to produce), a format or the
/// strip as "none named" - the module grammar retried as a script
/// (`tsv_ts::__private::parse_or_fallback_into`).
#[cfg(feature = "_internal_exports")]
fn wasm_source_type(
    source_type: TextArg,
    allowed: bool,
    family: Family,
) -> Result<Option<tsv_ts::Goal>, String> {
    let source_type = source_type.text("sourceType", "'script' or 'module'")?;
    tsv_binding::decode_source_type(source_type.as_deref(), allowed, family, |source_type| {
        source_type.parse::<tsv_ts::Goal>().ok()
    })
}

/// Decode the flat exports' optional `source_type` ([`wasm_source_type`]) and `dialect`
/// (`"js"` / `"ts"`) arguments into how the source is read, the dialect refused as the source
/// type is (`tsv_binding::decode_dialect`). An unset dialect is TypeScript.
#[cfg(any(feature = "parse", feature = "format", feature = "imports"))]
fn wasm_reading(
    source_type: TextArg,
    dialect: TextArg,
    allowed: bool,
    family: Family,
) -> Result<Reading, String> {
    let goal = wasm_source_type(source_type, allowed, family)?;
    let dialect = dialect.text("dialect", "'js' or 'ts'")?;
    let dialect = tsv_binding::decode_dialect(dialect.as_deref(), allowed, family, |dialect| {
        dialect.parse::<Dialect>().ok()
    })?;
    Ok(Reading {
        goal,
        dialect: dialect.unwrap_or_default(),
    })
}

/// A view of a tape's words in this instance's linear memory, no copy: a `Uint32Array` over
/// `words` (`(offset, len)`, the address and word count [`tape_words_at`] reads off the words
/// `parse_tape!` lends it), its exact bytes the header's length.
///
/// The words are the thread's parked tape sink's own buffer (`tsv_binding::tape::with_tape_sink`,
/// take and park, so a trap inside the export leaves the slot empty - the next call starts a
/// fresh sink - rather than locked), laid out where the writer wrote them, so the one buffer the
/// sink keeps is the one the host reads, and they stay where they are once the export returns.
/// The view is built last, from the memory's buffer as it stands after every growth the call
/// made, and reads through the safe typed-array constructor over that buffer, never
/// `Uint32Array::view`.
///
/// **The view's lifetime is the host's to keep short.** It reads valid words until the next
/// call into this instance: a tape export overwrites the buffer, and any growth of the memory
/// detaches the view's buffer. The npm facade decodes it synchronously, calling nothing in
/// between; a host reading the raw export directly must do the same, or copy. The buffer is
/// parked uncapped - an instance keeps what its largest input grew, like its stores and doc
/// arena (`reinstantiate()` is the release valve).
#[cfg(feature = "parse")]
fn tape_view((offset, len): (u32, u32)) -> JsValue {
    let memory = wasm_bindgen::memory().unchecked_into::<js_sys::WebAssembly::Memory>();
    js_sys::Uint32Array::new_with_byte_offset_and_length(&memory.buffer(), offset, len).into()
}

/// Where a tape's words sit in linear memory, for [`tape_view`]: a pointer into linear memory
/// is a 32-bit offset on the shipped target.
#[cfg(feature = "parse")]
fn tape_words_at(words: &[u32], _len: usize) -> (u32, u32) {
    (words.as_ptr() as usize as u32, words.len() as u32)
}

/// A tape the sink refused, thrown as a plain `Error`: a tape the writers write is refused only
/// on size (a source too long for the tape's signed string offsets), or for a writer bug the
/// sink caught.
#[cfg(feature = "parse")]
fn tape_failure(e: tsv_binding::tape::SinkError) -> Failure {
    Failure::Thrown(err(tsv_binding::tape::tape_failure_message(e)))
}

/// Generate `parse_internal_<lang>` / `parse_tape_<lang>` / `format_<lang>` WASM functions for
/// one language module. The parse exports are gated on `parse` (so the format-only build
/// excludes the writers; `parse_internal_*` on `bench`, which implies it)
/// and `format_*` on `format` (so the parse-only build drops the printers at
/// link time). Every export shares one flat signature, `(source, source_type?, dialect?)`
/// (the same one `tsv_napi`'s addon takes), with `$goalness` (`goal` / `nogoal`)
/// selecting whether a source type or a dialect is accepted. The options bag, the
/// `{locations: true}` sugar and the published declarations are the npm
/// packages' hand-written facade (`npm/api.js` + `facade_format.d.ts`), shared with the
/// native `@fuzdev/tsv`; the declarations wasm-bindgen generates here type only the
/// raw module.
// The bodies parse the source into per-thread stores and run the
// tape write/format/no-op over it. Every language crate is interner-free
// (identifier and element/attribute names are span-identity), so these are
// uniform across svelte/typescript/css — no per-language arity split. WASM is
// single-threaded, so the thread-local stores are a module static.
macro_rules! lang_bindings {
    (
        $goalness:ident,
        $parse_internal_fn:ident,
        $parse_internal_body:ident,
        $parse_tape_fn:ident,
        $format_fn:ident,
        $lang:ident $(,)?
    ) => {
        /// `parse_internal_<lang>` over arguments already read off JS, its errors still Rust
        /// values, so a native test can run it: the outer error is a refused argument.
        #[cfg(feature = "bench")]
        fn $parse_internal_body(
            source: &str,
            source_type: TextArg,
            dialect: TextArg,
        ) -> Result<Result<(), Error>, String> {
            let reading = wasm_reading(
                source_type,
                dialect,
                goal_allowed!($goalness),
                Family::Parse,
            )?;
            Ok(parse_internal!(
                $goalness,
                $lang,
                source,
                reading,
                |e: Error| e
            ))
        }

        /// Parse only, no serialization - the benchmark coverage/throughput probe:
        /// `undefined`, or the `{ok: false, error}` a parse failure is returned as. Compiled
        /// only under the `bench` feature, which no published package enables.
        #[cfg(feature = "bench")]
        #[wasm_bindgen]
        pub fn $parse_internal_fn(
            source: &str,
            source_type: JsValue,
            dialect: JsValue,
        ) -> Result<JsValue, JsValue> {
            let parsed =
                $parse_internal_body(source, TextArg::read(&source_type), TextArg::read(&dialect))
                    .map_err(err)?;
            match parsed {
                Ok(()) => Ok(JsValue::UNDEFINED),
                Err(e) => parse_failure(&e).into_return(),
            }
        }

        /// Parse source into its tape - the binary parse wire (`docs/tape_format.md`) - as a
        /// `Uint32Array` VIEW of this instance's memory ([`tape_view`]: valid until the next
        /// call into the instance), whose exact bytes are the header's length; or the
        /// `{ok: false, error}` a parse failure is returned as. Engine plumbing: the npm
        /// facade's `parse_<lang>` decodes it, and no published entry exports it.
        #[cfg(feature = "parse")]
        #[wasm_bindgen]
        pub fn $parse_tape_fn(
            source: &str,
            source_type: JsValue,
            dialect: JsValue,
        ) -> Result<JsValue, JsValue> {
            let reading = wasm_reading(
                TextArg::read(&source_type),
                TextArg::read(&dialect),
                goal_allowed!($goalness),
                Family::Parse,
            )
            .map_err(err)?;
            parse_tape!(
                $goalness,
                $lang,
                source,
                reading,
                tape_words_at,
                |e: Error| parse_failure(&e),
                tape_failure
            )
            .map(tape_view)
            .or_else(Failure::into_return)
        }

        /// Format source: the formatted string, or the `{ok: false, error}` a parse failure
        /// or a refusal is returned as. The source type shapes only the parse the formatter
        /// runs; omitted, it means none was named - the module grammar, retried as a script.
        /// The dialect says whether the source is read as JS or TypeScript, `ts` when omitted.
        #[cfg(feature = "format")]
        #[wasm_bindgen]
        pub fn $format_fn(
            source: &str,
            source_type: JsValue,
            dialect: JsValue,
        ) -> Result<JsValue, JsValue> {
            let reading = wasm_reading(
                TextArg::read(&source_type),
                TextArg::read(&dialect),
                goal_allowed!($goalness),
                Family::Format,
            )
            .map_err(err)?;
            let formatted: Result<String, Failure> =
                parse_format!($goalness, $lang, source, reading, |e: Error| {
                    parse_failure(&e)
                });
            match formatted {
                Ok(code) => Ok(JsValue::from(code)),
                Err(failure) => failure.into_return(),
            }
        }
    };
}

lang_bindings!(
    nogoal,
    parse_internal_svelte,
    parse_internal_svelte_body,
    parse_tape_svelte,
    format_svelte,
    tsv_svelte,
);
lang_bindings!(
    goal,
    parse_internal_typescript,
    parse_internal_typescript_body,
    parse_tape_typescript,
    format_typescript,
    tsv_ts,
);
lang_bindings!(
    nogoal,
    parse_internal_css,
    parse_internal_css_body,
    parse_tape_css,
    format_css,
    tsv_css,
);

// The wasm32 layout pins: compiled for the shipped bundles' target only.
#[cfg(target_arch = "wasm32")]
mod layout;

#[cfg(all(
    test,
    any(
        feature = "parse",
        feature = "format",
        feature = "strip",
        feature = "imports"
    )
))]
mod tests {
    use super::{Family, TextArg, wasm_source_type};
    #[cfg(any(feature = "parse", feature = "format", feature = "imports"))]
    use super::{Reading, wasm_reading};

    fn text(value: &str) -> TextArg {
        TextArg::Text(value.to_owned())
    }

    /// The raw module's decoder: an unset source type stays unset (each family reads
    /// it its own way), a set one decodes exactly, and both refusals are worded as
    /// `tsv_napi` words them, the goalless one as the facade does too.
    #[test]
    fn wasm_source_type_decodes_and_words_every_refusal() {
        assert_eq!(
            wasm_source_type(TextArg::Unset, true, Family::Parse),
            Ok(None)
        );
        assert_eq!(
            wasm_source_type(TextArg::Unset, false, Family::Format),
            Ok(None)
        );
        assert_eq!(
            wasm_source_type(text("script"), true, Family::Parse),
            Ok(Some(tsv_ts::Goal::Script))
        );
        assert_eq!(
            wasm_source_type(text("module"), true, Family::Format),
            Ok(Some(tsv_ts::Goal::Module))
        );
        assert_eq!(
            wasm_source_type(TextArg::Unset, true, Family::Strip),
            Ok(None)
        );
        assert_eq!(
            wasm_source_type(text("script"), true, Family::Strip),
            Ok(Some(tsv_ts::Goal::Script))
        );
        assert_eq!(
            wasm_source_type(TextArg::Unset, true, Family::Imports),
            Ok(None)
        );
        assert_eq!(
            wasm_source_type(text("module"), true, Family::Imports),
            Ok(Some(tsv_ts::Goal::Module))
        );
        // a goalless language refuses the axis, `"module"` included
        for (family, noun) in [
            (Family::Parse, "parse"),
            (Family::Format, "format"),
            (Family::Imports, "imports"),
        ] {
            for value in ["script", "module"] {
                assert_eq!(
                    wasm_source_type(text(value), false, family),
                    Err(format!(
                        "{noun} option 'sourceType' is only supported for TypeScript"
                    ))
                );
            }
        }
        assert_eq!(
            wasm_source_type(text("sloppy"), true, Family::Parse),
            Err("invalid sourceType 'sloppy' (expected 'script' or 'module')".to_owned())
        );
        // the empty string is a string — refused by value, as the facade refuses it
        assert_eq!(
            wasm_source_type(text(""), true, Family::Parse),
            Err("invalid sourceType '' (expected 'script' or 'module')".to_owned())
        );
    }

    /// A value that is not a string is refused by its kind (never coerced to `""` and
    /// read as `invalid sourceType ''`, which is what the glue's `Option<String>` did),
    /// and ahead of the goal-axis refusal, as N-API's conversion refuses it first.
    #[test]
    fn wasm_source_type_names_a_wrong_typed_value() {
        for (kind, article) in [
            ("number", "a"),
            ("boolean", "a"),
            ("object", "an"),
            ("array", "an"),
            ("bigint", "a"),
            ("symbol", "a"),
            ("function", "a"),
        ] {
            for allowed in [true, false] {
                assert_eq!(
                    wasm_source_type(TextArg::Other(kind.to_owned()), allowed, Family::Parse),
                    Err(format!(
                        "invalid sourceType: expected a string ('script' or 'module'), \
                         got {article} {kind}"
                    ))
                );
            }
        }
    }

    /// The dialect decodes beside the source type, and its refusals are worded as that one's.
    #[test]
    #[cfg(any(feature = "parse", feature = "format", feature = "imports"))]
    fn wasm_reading_decodes_and_words_every_dialect_refusal() {
        let read =
            |dialect, allowed| wasm_reading(TextArg::Unset, dialect, allowed, Family::Format);
        for allowed in [true, false] {
            assert_eq!(read(TextArg::Unset, allowed), Ok(Reading::ts(None)));
        }
        assert_eq!(read(text("ts"), true), Ok(Reading::ts(None)));
        assert_eq!(read(text("js"), true), Ok(Reading::js(None)));
        assert_eq!(
            wasm_reading(text("script"), text("js"), true, Family::Parse),
            Ok(Reading::js(Some(tsv_ts::Goal::Script)))
        );
        for value in ["js", "ts"] {
            assert_eq!(
                read(text(value), false),
                Err("format option 'dialect' is only supported for TypeScript".to_owned())
            );
        }
        assert_eq!(
            read(text("JS"), true),
            Err("invalid dialect 'JS' (expected 'js' or 'ts')".to_owned())
        );
        assert_eq!(
            read(TextArg::Other("object".to_owned()), true),
            Err("invalid dialect: expected a string ('js' or 'ts'), got an object".to_owned())
        );
    }

    /// `parse_internal_typescript` reads the source in the dialect named: JS alone reads this
    /// text.
    #[test]
    #[cfg(feature = "bench")]
    fn typescript_dialect_switches_parse_internal() {
        let read = |dialect| {
            super::parse_internal_typescript_body("f(a < b, c >\n d);\n", TextArg::Unset, dialect)
                .expect("the arguments are taken")
        };
        assert!(read(text("js")).is_ok());
        assert!(read(text("ts")).is_err());
        assert!(read(TextArg::Unset).is_err());
    }
}
