//! C FFI bindings for tsv
//!
//! Provides parse (the JSON wire, and the binary tape through `tsv_parse_tape_<lang>`) and
//! format functions with C ABI for use from any language with C FFI support (Deno, Node.js
//! via koffi/ffi-napi, Python ctypes, etc.).
//!
//! # The uniform signature
//!
//! Every export that returns a payload takes the same six arguments —
//! `(source_ptr, source_len, source_type, dialect, out_len, out_status)` — and returns one
//! `*mut u8`. One shape per language and operation: there is no goalless twin of
//! a goal-aware export, and no arity that varies by language. `source_type` is the
//! parse goal (`0` = module, `1` = script, `2` = unspecified); a language with no
//! goal axis (Svelte, CSS) *rejects* code `1` rather than ignoring it, so a caller
//! cannot believe it selected a source type that was silently dropped. Code `2` is
//! **format-only**: it says the caller named no source type, which a formatter
//! answers with the module grammar retried as a script and a parser has no answer
//! for (its wire's `Program.sourceType` is a claim one grammar has to produce), so
//! a parse export refuses it.
//!
//! `dialect` says whether a TypeScript export reads the source as TypeScript or JS (`0` = ts,
//! `1` = js), where the two give one text different meanings: `f(a<b, c>(d))` is two
//! comparisons in JS and one generic call in TypeScript. Code `1` is no check that the source
//! is JS: type annotations are still accepted. There is no unspecified code, since a caller with no
//! dialect to name gets TypeScript, which `0` says. Svelte and CSS *reject* code `1` as they
//! do a script's: a Svelte document's own `lang` names its scripts' dialect.
//!
//! The source buffer is decoded first, then the source type, then the dialect: there is one
//! error per call, and the earlier failure wins.
//!
//! # Errors: the status word, not the payload
//!
//! `out_status` receives [`TSV_STATUS_OK`] or [`TSV_STATUS_ERROR`], written
//! exactly once per call alongside `out_len`. That word — never the payload's
//! shape — is what tells success from failure. The payload of a failed call is a
//! `{"error": "…"}` JSON object, but a caller must not sniff for it: formatted
//! output is arbitrary source text, so no prefix test can be sound in general.
//!
//! # Memory Management
//!
//! All functions that return `*mut u8` allocate memory that the caller must free
//! by calling `tsv_free(ptr, len)` with the returned pointer and length — on the
//! error path too. The one exception is the tape family (`tsv_parse_tape_<lang>`), whose
//! payloads are word allocations (4-aligned, so a host can view the tape's words in place)
//! freed by `tsv_free_tape(ptr, len)` instead, on the error path too.
//!
//! # Safety
//!
//! These functions use raw pointers for FFI compatibility. The caller must ensure:
//! - `source_ptr` is readable for `source_len` bytes (a null `source_ptr` with
//!   `source_len == 0` is accepted as the empty source; a null pointer with a
//!   non-zero length is reported through [`TSV_STATUS_ERROR`]). The bytes need
//!   not be UTF-8: invalid UTF-8 is reported through [`TSV_STATUS_ERROR`]
//! - the source buffer is not mutated for the duration of the call
//! - `out_len` points to a `usize` and `out_status` to a `u32`, each properly
//!   aligned and valid for writes
//! - neither out-param overlaps the source buffer
//! - The returned pointer is freed exactly once via `tsv_free` (`tsv_free_tape` for
//!   anything a `tsv_parse_tape_<lang>` export returns, its error text included)

use std::panic;
use std::slice;

// The per-thread reusable doc arena lives in `tsv_lang` (`tsv_lang::doc::arena::with_doc_arena`,
// reached through `tsv_binding`'s `parse_format!` — see the arena module's docs for the reuse
// rationale + soundness; the FFI path additionally relies on its take/park leaving the slot
// usable after a `catch_unwind`-caught panic). The goal-axis macros and every export body
// (`parse_convert!`, `parse_internal!`, `parse_tape!`, `parse_format!`) come from
// `tsv_binding`, so the three bindings share ONE definition of which languages have a goal
// and of what each export does, rather than three hand-synced copies; a caught panic's text is the
// crate's `format_panic`, the one `tsv_napi` throws.
use tsv_binding::format_panic;
#[cfg(feature = "format")]
use tsv_binding::parse_format;
#[cfg(any(feature = "parse", feature = "format"))]
use tsv_binding::{Family, goal_allowed};
#[cfg(feature = "parse")]
use tsv_binding::{parse_convert, parse_internal, parse_tape};
#[cfg(any(feature = "parse", feature = "format"))]
use tsv_ts::__private::Reading;
#[cfg(any(feature = "parse", feature = "format"))]
use tsv_ts::Dialect;

/// `*out_status` for a call that produced its payload: the returned bytes are the
/// wire JSON, the tape, the formatted source, or (for `tsv_parse_internal_*`) empty.
pub const TSV_STATUS_OK: u32 = 0;

/// `*out_status` for a call that failed: the returned bytes are a
/// `{"error": "…"}` JSON object.
///
/// The status word is the whole test. Sniffing the payload for the `{"error"` prefix
/// would be sound only because tsv normalizes strings to single quotes — a correctness
/// dependency on a *style* setting, over a channel that carries arbitrary formatted
/// source.
pub const TSV_STATUS_ERROR: u32 = 1;

/// How an export family renders an error payload: [`error_result`] for the byte payloads,
/// `tape_error_result` (the `parse` feature) for the tape exports' word payloads — so a
/// payload is always freed by its own family's free function, whatever the status.
///
/// # Safety
/// The renderers' own contract ([`bytes_to_ptr`]'s): both out-params aligned, valid for
/// writes, and not overlapping a buffer the caller still borrows.
type ErrorRenderer = unsafe fn(&str, *mut usize, *mut u32) -> *mut u8;

/// Decode the caller's source buffer and render a payload from it: either `f`'s,
/// or an error payload (rendered by `error_result`) when the buffer can't be decoded.
///
/// The `&str` is handed *into* `f` rather than returned, which is what bounds
/// its lifetime to this call. Returning it would need a lifetime appearing only
/// in the return type — caller-chosen, `'static` included, with nothing tying it
/// to the host's buffer (the `CStr::from_ptr` shape). Passing it down makes that
/// unrepresentable, and matches the `with_*` idiom the rest of the crate and
/// `tsv_binding` already use.
///
/// Exactly one payload is rendered per call — `f` runs only on the paths that
/// don't render an error — so `out_len` and `out_status` are each written exactly
/// once either way.
///
/// # Safety
/// - `source_ptr` must be readable for `source_len` bytes (a null `source_ptr` is
///   tolerated when `source_len` is 0, and reported as an error otherwise); invalid
///   UTF-8 is reported as an error, not assumed away
/// - the source buffer must not be mutated until this call returns: `f` borrows it
///   as a `&str`
/// - `out_len` must be properly aligned and valid for writes of a `usize`
/// - `out_status` must be properly aligned and valid for writes of a `u32`
/// - neither out-param may overlap the source buffer, which is still borrowed
///   when they are written
#[expect(
    unsafe_code,
    reason = "reads the caller's raw source buffer and forwards the out-params"
)]
unsafe fn with_extracted_source(
    source_ptr: *const u8,
    source_len: usize,
    out_len: *mut usize,
    out_status: *mut u32,
    error_result: ErrorRenderer,
    f: impl FnOnce(&str) -> *mut u8,
) -> *mut u8 {
    // An empty source needs no read at all — and short-circuiting matters for
    // soundness: `slice::from_raw_parts` requires a non-null pointer even for
    // length 0, while FFI hosts commonly hand (null, 0) for an empty buffer
    // (e.g. Deno's `UnsafePointer.of` on an empty typed array is null).
    if source_len == 0 {
        return f("");
    }
    if source_ptr.is_null() {
        // SAFETY: `error_result` needs `out_len` / `out_status` aligned and valid
        // for writes, which is this function's own contract, forwarded.
        return unsafe { error_result("Null source pointer", out_len, out_status) };
    }
    // SAFETY: the caller guarantees `source_ptr` is readable for `source_len` bytes
    // (the null/empty cases are handled above), that the buffer is not mutated
    // until this call returns (the slice, and the `&str` over it, live across
    // `f`), and that the out-params `f`'s path writes do not overlap it.
    let bytes = unsafe { slice::from_raw_parts(source_ptr, source_len) };
    match std::str::from_utf8(bytes) {
        Ok(s) => f(s),
        // SAFETY: `error_result` needs `out_len` / `out_status` aligned and valid
        // for writes, which is this function's own contract, forwarded.
        Err(e) => unsafe { error_result(&format!("Invalid UTF-8: {e}"), out_len, out_status) },
    }
}

/// Helper to convert source pointer to &str and run a closure returning the
/// output payload verbatim (formatted source `String`, or already-serialized
/// JSON wire bytes — the parse path returns `Vec<u8>` so the writer's
/// UTF-8-by-construction output is never re-validated; the benchmark-only
/// internal-parse path returns an empty `Vec`, which renders as empty output).
/// Catches panics (when built with `panic = "unwind"`) and reports them through
/// the error status.
///
/// # Safety
/// Same contract as [`with_extracted_source`]: the source buffer readable for
/// `source_len` bytes and unmutated for the call, both out-params properly aligned,
/// valid for writes, and not overlapping it.
#[expect(
    unsafe_code,
    reason = "forwards the caller's raw source buffer and out-params"
)]
unsafe fn with_source_string<F, B>(
    source_ptr: *const u8,
    source_len: usize,
    out_len: *mut usize,
    out_status: *mut u32,
    f: F,
) -> *mut u8
where
    F: FnOnce(&str) -> Result<B, String> + panic::UnwindSafe,
    B: Into<Vec<u8>>,
{
    let render = |source: &str| match panic::catch_unwind(|| f(source)) {
        // SAFETY: `bytes_to_ptr` needs `out_len` / `out_status` aligned and valid
        // for writes, which is this function's own contract. The captured raw
        // out-params are still valid when this closure runs: `with_extracted_source`
        // invokes it at most once, synchronously, before returning.
        Ok(Ok(result)) => unsafe { bytes_to_ptr(result, TSV_STATUS_OK, out_len, out_status) },
        // SAFETY: as above — the out-params are this function's contract, still
        // valid during the synchronous call.
        Ok(Err(e)) => unsafe { error_result(&e, out_len, out_status) },
        // SAFETY: as above — the out-params are this function's contract, still
        // valid during the synchronous call.
        Err(payload) => unsafe { error_result(&format_panic(&*payload), out_len, out_status) },
    };
    // SAFETY: `with_extracted_source`'s contract (the source buffer and both
    // out-params) is this function's own, forwarded verbatim.
    unsafe {
        with_extracted_source(
            source_ptr,
            source_len,
            out_len,
            out_status,
            error_result,
            render,
        )
    }
}

/// [`with_source_string`] for the tape exports: `f` returns the tape's words, an exact copy
/// it owns, and their length in bytes, and every payload — the tape, or an error's
/// `{"error": "…"}` JSON — is a word allocation ([`words_to_ptr`]), 4-aligned by its type so
/// a host can view the tape's words in place, and freed by [`tsv_free_tape`].
///
/// # Safety
/// Same contract as [`with_extracted_source`]: the source buffer readable for
/// `source_len` bytes and unmutated for the call, both out-params properly aligned,
/// valid for writes, and not overlapping it.
#[cfg(feature = "parse")]
#[expect(
    unsafe_code,
    reason = "forwards the caller's raw source buffer and out-params"
)]
unsafe fn with_source_tape<F>(
    source_ptr: *const u8,
    source_len: usize,
    out_len: *mut usize,
    out_status: *mut u32,
    f: F,
) -> *mut u8
where
    F: FnOnce(&str) -> Result<(Vec<u32>, usize), String> + panic::UnwindSafe,
{
    let render = |source: &str| {
        let written = panic::catch_unwind(|| f(source));
        match written {
            // SAFETY: `words_to_ptr` needs `out_len` / `out_status` aligned and valid for
            // writes, which is this function's own contract, and `len` is the tape's byte
            // length within `words` (`TapeSink::finish_words`' return). The captured raw
            // out-params are still valid: `with_extracted_source` invokes this closure at
            // most once, synchronously, before returning.
            Ok(Ok((words, len))) => unsafe {
                words_to_ptr(words, len, TSV_STATUS_OK, out_len, out_status)
            },
            // SAFETY: as above — the out-params are this function's contract, still
            // valid during the synchronous call.
            Ok(Err(e)) => unsafe { tape_error_result(&e, out_len, out_status) },
            // SAFETY: as above — the out-params are this function's contract, still
            // valid during the synchronous call.
            Err(payload) => unsafe {
                tape_error_result(&format_panic(&*payload), out_len, out_status)
            },
        }
    };
    // SAFETY: `with_extracted_source`'s contract (the source buffer and both
    // out-params) is this function's own, forwarded verbatim.
    unsafe {
        with_extracted_source(
            source_ptr,
            source_len,
            out_len,
            out_status,
            tape_error_result,
            render,
        )
    }
}

/// Convert an output payload (JSON bytes or a formatted `String` — anything
/// byte-convertible) to a raw pointer, writing the length to `out_len` and
/// `status` to `out_status`.
///
/// The single site that writes either out-param for a byte payload (`words_to_ptr` is the
/// tape family's), so the two can never disagree about which call they describe.
///
/// # Safety
/// - `out_len` must be properly aligned and valid for writes of a `usize`,
///   `out_status` of a `u32`
/// - neither may overlap a buffer the caller still holds a borrow of (the source)
/// - the returned pointer owns a boxed slice of the written length, and is
///   released only by `tsv_free(ptr, len)` with that same length
#[expect(unsafe_code, reason = "writes the caller's raw out-params")]
unsafe fn bytes_to_ptr(
    payload: impl Into<Vec<u8>>,
    status: u32,
    out_len: *mut usize,
    out_status: *mut u32,
) -> *mut u8 {
    let bytes = payload.into().into_boxed_slice();
    // SAFETY: the caller guarantees `out_len` is properly aligned and valid for
    // writes of a `usize` and `out_status` of a `u32`, and that neither overlaps the
    // still-borrowed source buffer (this function's `# Safety` contract).
    unsafe {
        *out_len = bytes.len();
        *out_status = status;
    }
    Box::into_raw(bytes).cast::<u8>()
}

/// The `{"error": "…"}` payload every error status carries, `message` JSON-escaped.
fn error_json(message: &str) -> String {
    let error = serde_json::json!({ "error": message });
    #[expect(clippy::unwrap_used)] // JSON serialization of simple object won't fail
    serde_json::to_string(&error).unwrap()
}

/// Report an error: [`TSV_STATUS_ERROR`] plus a `{"error": "…"}` JSON payload the
/// caller still owns and must free.
///
/// # Safety
/// Same contract as [`bytes_to_ptr`], which renders the payload.
#[expect(unsafe_code, reason = "forwards the caller's raw out-params")]
unsafe fn error_result(message: &str, out_len: *mut usize, out_status: *mut u32) -> *mut u8 {
    let json = error_json(message);
    // SAFETY: this function's contract is `bytes_to_ptr`'s, forwarded verbatim.
    unsafe { bytes_to_ptr(json, TSV_STATUS_ERROR, out_len, out_status) }
}

/// A word payload as the tape exports return it: `words` leaked as a `Box<[u32]>` (its
/// length is its capacity — a copy of `TapeSink::finish_words`' words and [`pack_words`] are exact,
/// so no reallocation happens here) and its address returned as the uniform `*mut u8`,
/// 4-aligned by the allocation's type; `len`, the payload's length in BYTES (the last word's
/// padding not counted), written to `out_len` and `status` to `out_status`.
///
/// # Safety
/// - as [`bytes_to_ptr`] for the two out-params
/// - `len` must lie within `words`' bytes and past its last word's start, so
///   `len.div_ceil(4) == words.len()` — what [`tsv_free_tape`] rebuilds the allocation from
#[cfg(feature = "parse")]
#[expect(unsafe_code, reason = "writes the caller's raw out-params")]
unsafe fn words_to_ptr(
    words: Vec<u32>,
    len: usize,
    status: u32,
    out_len: *mut usize,
    out_status: *mut u32,
) -> *mut u8 {
    debug_assert_eq!(len.div_ceil(4), words.len());
    let words = words.into_boxed_slice();
    // SAFETY: the caller guarantees `out_len` is properly aligned and valid for
    // writes of a `usize` and `out_status` of a `u32`, and that neither overlaps the
    // still-borrowed source buffer (this function's `# Safety` contract).
    unsafe {
        *out_len = len;
        *out_status = status;
    }
    Box::into_raw(words).cast::<u8>()
}

/// `bytes` packed into words, in memory order, the last word zero-padded.
#[cfg(feature = "parse")]
fn pack_words(bytes: &[u8]) -> Vec<u32> {
    let mut words = Vec::with_capacity(bytes.len().div_ceil(4));
    let (chunks, rest) = bytes.as_chunks::<4>();
    words.extend(chunks.iter().map(|&word| u32::from_ne_bytes(word)));
    if !rest.is_empty() {
        let mut last = [0u8; 4];
        last[..rest.len()].copy_from_slice(rest);
        words.push(u32::from_ne_bytes(last));
    }
    words
}

/// [`error_result`] for the tape exports: the same `{"error": "…"}` payload, in a word
/// allocation ([`words_to_ptr`]), so it is freed by [`tsv_free_tape`] like the tape.
///
/// # Safety
/// Same contract as [`bytes_to_ptr`] for the two out-params.
#[cfg(feature = "parse")]
#[expect(unsafe_code, reason = "forwards the caller's raw out-params")]
unsafe fn tape_error_result(message: &str, out_len: *mut usize, out_status: *mut u32) -> *mut u8 {
    let json = error_json(message);
    let words = pack_words(json.as_bytes());
    // SAFETY: this function's contract is `words_to_ptr`'s for the out-params, and the
    // packed words hold exactly `json.len()` bytes, padded to a whole word.
    unsafe { words_to_ptr(words, json.len(), TSV_STATUS_ERROR, out_len, out_status) }
}

/// The C-ABI source-type codes, the one spelling of the `u32` every entry point
/// takes (`benches/js/lib/ffi.ts` restates them by hand — there is no header).
/// `SOURCE_TYPE_MODULE` parses a module; `SOURCE_TYPE_SCRIPT` a standalone script,
/// TypeScript only; `SOURCE_TYPE_UNSPECIFIED` names none — accepted by the format
/// exports alone, where it is the module-then-script fallback.
pub const SOURCE_TYPE_MODULE: u32 = 0;
/// See [`SOURCE_TYPE_MODULE`].
pub const SOURCE_TYPE_SCRIPT: u32 = 1;
/// See [`SOURCE_TYPE_MODULE`].
pub const SOURCE_TYPE_UNSPECIFIED: u32 = 2;

/// The C-ABI dialect codes, the `u32` every entry point takes after its source type
/// (restated by hand where the source-type codes are). `DIALECT_TS` reads the source as
/// TypeScript, and is the code every other language takes; `DIALECT_JS` as JS, TypeScript
/// exports only.
pub const DIALECT_TS: u32 = 0;
/// See [`DIALECT_TS`].
pub const DIALECT_JS: u32 = 1;

/// Map the C-ABI source-type code to `tsv_ts::Goal` ([`SOURCE_TYPE_MODULE`],
/// [`SOURCE_TYPE_SCRIPT`]), or to **no** source type ([`SOURCE_TYPE_UNSPECIFIED`],
/// format exports only).
///
/// `allowed` is the language's goal axis ([`goal_allowed!`]). Code `1` against a
/// language that has none is an **error**, not a silent Module: Svelte
/// hard-wires `Module` and CSS has no goal, so a caller passing `1` there asked
/// for something that cannot be honored and must be told — the same stance
/// `tsv_wasm`'s `wasm_source_type` and `tsv_napi`'s `napi_source_type` take.
/// Code `0` (module) is accepted on every language, the goalless ones included —
/// the one place this binding parts from its two siblings, which refuse even
/// `'module'` there. It is forced by the shape: a `u32` is a required argument, so a
/// caller of `tsv_parse_css` must name *some* code, parse refuses `2`, and `0` is the
/// only neutral spelling left; a Svelte or CSS caller is not agreeing to a goal by
/// passing it, only filling the slot. Code `2` — the caller named none — is accepted
/// on **every** language but only from the format exports ([`Family::Format`]): a
/// formatter answers it with the module-then-script fallback, and one with no goal axis
/// has nothing to answer at all, while a parse export's wire carries a
/// `Program.sourceType` that one settled grammar has to produce. Any unrecognized code is an error whatever the language,
/// and the expectation it names is that call's own — a goalless or parse-side caller
/// is never told that a code the arm above it refuses would have worked.
#[cfg(any(feature = "parse", feature = "format"))]
fn ffi_source_type(
    source_type: u32,
    allowed: bool,
    family: Family,
) -> Result<Option<tsv_ts::Goal>, String> {
    let unspecified = family == Family::Format;
    match source_type {
        SOURCE_TYPE_MODULE => Ok(Some(tsv_ts::Goal::Module)),
        SOURCE_TYPE_SCRIPT if allowed => Ok(Some(tsv_ts::Goal::Script)),
        SOURCE_TYPE_SCRIPT => Err(
            "source type code 1 (script) is only supported for TypeScript (expected 0 = module)"
                .to_string(),
        ),
        SOURCE_TYPE_UNSPECIFIED if unspecified => Ok(None),
        SOURCE_TYPE_UNSPECIFIED => Err(
            "source type code 2 (unspecified) is only supported for format (expected 0 = module)"
                .to_string(),
        ),
        other => Err(format!(
            "invalid source type code {other} (expected {})",
            match (allowed, unspecified) {
                (true, true) => "0 = module, 1 = script or 2 = unspecified",
                (true, false) => "0 = module or 1 = script",
                (false, true) => "0 = module or 2 = unspecified",
                (false, false) => "0 = module",
            }
        )),
    }
}

/// Map the C-ABI dialect code to [`Dialect`] ([`DIALECT_TS`], [`DIALECT_JS`]).
///
/// `allowed` is [`ffi_source_type`]'s, and so is the stance: code `1` on a language that has no
/// dialect to choose is an error, and code `0` is accepted on every one, since a `u32` can't be
/// left out. No code says that the caller named none: every family reads that as TypeScript.
#[cfg(any(feature = "parse", feature = "format"))]
fn ffi_dialect(dialect: u32, allowed: bool) -> Result<Dialect, String> {
    match dialect {
        DIALECT_TS => Ok(Dialect::Ts),
        DIALECT_JS if allowed => Ok(Dialect::Js),
        DIALECT_JS => Err(
            "dialect code 1 (js) is only supported for TypeScript (expected 0 = ts)".to_string(),
        ),
        other => Err(format!(
            "invalid dialect code {other} (expected {})",
            if allowed {
                "0 = ts or 1 = js"
            } else {
                "0 = ts"
            }
        )),
    }
}

/// How an export's two codes say its source is read: [`ffi_source_type`], then [`ffi_dialect`].
#[cfg(any(feature = "parse", feature = "format"))]
fn ffi_reading(
    source_type: u32,
    dialect: u32,
    allowed: bool,
    family: Family,
) -> Result<Reading, String> {
    Ok(Reading {
        goal: ffi_source_type(source_type, allowed, family)?,
        dialect: ffi_dialect(dialect, allowed)?,
    })
}

/// Generate `tsv_parse_<lang>` / `tsv_parse_internal_<lang>` / `tsv_parse_tape_<lang>` /
/// `tsv_format_<lang>` C FFI functions for one language module.
///
/// # Safety (applies to every generated function)
/// - `source_ptr` must be readable for `source_len` bytes (invalid UTF-8 is
///   reported through `TSV_STATUS_ERROR`), and the buffer unmutated for the call
/// - `out_len` must point to a properly aligned `usize` and `out_status` to a
///   properly aligned `u32`, each valid for writes and not overlapping the source
/// - Caller must free returned pointer via `tsv_free(ptr, *out_len)`, or
///   `tsv_free_tape(ptr, *out_len)` for `tsv_parse_tape_<lang>`'s
// One export per (language, operation) — every one taking the same six
// arguments. The `$goalness` axis decides only whether a non-Module source-type CODE and a
// non-TypeScript dialect CODE are accepted, never the arity: an FFI host writes one call shape and one symbol
// table, and there is no goalless twin to drift from its goal-aware sibling.
//
// At Script goal `await` is an ordinary identifier — so a top-level `await` with an
// operand is a syntax error — and so are top-level `import`/`export` declarations,
// `import.meta` and a top-level `for await`. See `tsv parse --source-type` /
// `tsv format --source-type` and `tsv_ts::__private::parse_as`.
//
// `tsv_wasm` and `tsv_napi` spell the same axes as optional strings (the
// npm facade over both turns them into a `{sourceType, dialect}` bag); each binding's own
// `lang_bindings!` builds its bodies from the SAME `tsv_binding` macros, over one
// `goal_allowed!` tag, so which languages have a goal axis is one fact in one place
// rather than three that agree today. See
// `crates/tsv_wasm/CLAUDE.md` §Format Options.
macro_rules! lang_bindings {
    (
        $goalness:ident,
        $parse_fn:ident,
        $parse_internal_fn:ident,
        $parse_tape_fn:ident,
        $format_fn:ident,
        $lang:ident $(,)?
    ) => {
        /// Parse source code and return the span-only JSON AST — `start`/`end` offsets,
        /// no per-node `loc` (Svelte also no `name_loc`): the language crate's
        /// `__private::convert_ast_json_bytes`, the JSON wire this binding and the CLI emit
        /// (the tape exports ship the same wire as the binary tape).
        ///
        /// # Safety
        /// See the module-level safety contract.
        #[cfg(feature = "parse")]
        #[expect(
            unsafe_code,
            reason = "a C ABI export: unmangled, over the caller's raw pointers"
        )]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $parse_fn(
            source_ptr: *const u8,
            source_len: usize,
            source_type: u32,
            dialect: u32,
            out_len: *mut usize,
            out_status: *mut u32,
        ) -> *mut u8 {
            // SAFETY: `with_source_string`'s contract (the source buffer and both
            // out-params) is this export's own, the module-level safety contract,
            // forwarded verbatim.
            unsafe {
                with_source_string(source_ptr, source_len, out_len, out_status, |source| {
                    // a parse export refuses the unspecified code — the wire's
                    // `Program.sourceType` is a claim one settled grammar must produce —
                    // so the goal is always set here
                    let reading = ffi_reading(
                        source_type,
                        dialect,
                        goal_allowed!($goalness),
                        Family::Parse,
                    )?;
                    parse_convert!(
                        $goalness,
                        $lang,
                        convert_ast_json_bytes,
                        source,
                        reading,
                        |e| format!("{e:#}")
                    )
                })
            }
        }

        /// Parse source to internal AST only (no conversion, no serialization).
        /// Returns an empty payload on success for minimal overhead benchmarking.
        ///
        /// # Safety
        /// See the module-level safety contract.
        #[cfg(feature = "parse")]
        #[expect(
            unsafe_code,
            reason = "a C ABI export: unmangled, over the caller's raw pointers"
        )]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $parse_internal_fn(
            source_ptr: *const u8,
            source_len: usize,
            source_type: u32,
            dialect: u32,
            out_len: *mut usize,
            out_status: *mut u32,
        ) -> *mut u8 {
            // SAFETY: `with_source_string`'s contract (the source buffer and both
            // out-params) is this export's own, the module-level safety contract,
            // forwarded verbatim.
            unsafe {
                with_source_string(source_ptr, source_len, out_len, out_status, |source| {
                    // parse export: the unspecified code is refused (see the first arm)
                    let reading = ffi_reading(
                        source_type,
                        dialect,
                        goal_allowed!($goalness),
                        Family::Parse,
                    )?;
                    // success renders as an empty payload
                    parse_internal!($goalness, $lang, source, reading, |e| format!("{e:#}"))
                        .map(|()| Vec::<u8>::new())
                })
            }
        }

        /// Parse source code and return its tape — the binary parse wire
        /// (`docs/tape_format.md`): the span-only wire `tsv_parse_<lang>` returns, written by
        /// the language's wire writer straight into words (its tape copy). `*out_len` is the
        /// tape's length in bytes, and the payload — the tape, or on an error status the
        /// `{"error": …}` JSON — is a word allocation, 4-aligned, freed by
        /// `tsv_free_tape(ptr, *out_len)`, never `tsv_free`.
        ///
        /// # Safety
        /// See the module-level safety contract; free with `tsv_free_tape`.
        #[cfg(feature = "parse")]
        #[expect(
            unsafe_code,
            reason = "a C ABI export: unmangled, over the caller's raw pointers"
        )]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $parse_tape_fn(
            source_ptr: *const u8,
            source_len: usize,
            source_type: u32,
            dialect: u32,
            out_len: *mut usize,
            out_status: *mut u32,
        ) -> *mut u8 {
            // SAFETY: `with_source_tape`'s contract (the source buffer and both
            // out-params) is this export's own, the module-level safety contract,
            // forwarded verbatim.
            unsafe {
                with_source_tape(source_ptr, source_len, out_len, out_status, |source| {
                    // parse export: the unspecified code is refused (see the first arm)
                    let reading = ffi_reading(
                        source_type,
                        dialect,
                        goal_allowed!($goalness),
                        Family::Parse,
                    )?;
                    parse_tape!(
                        $goalness,
                        $lang,
                        source,
                        reading,
                        |words: &[u32], len: usize| (words.to_vec(), len),
                        |e| format!("{e:#}"),
                        tsv_binding::tape::tape_failure_message
                    )
                })
            }
        }

        /// Format source code. The source type and dialect shape only the parse the formatter runs;
        /// formatting itself is non-configurable.
        ///
        /// # Safety
        /// See the module-level safety contract.
        #[cfg(feature = "format")]
        #[expect(
            unsafe_code,
            reason = "a C ABI export: unmangled, over the caller's raw pointers"
        )]
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $format_fn(
            source_ptr: *const u8,
            source_len: usize,
            source_type: u32,
            dialect: u32,
            out_len: *mut usize,
            out_status: *mut u32,
        ) -> *mut u8 {
            // SAFETY: `with_source_string`'s contract (the source buffer and both
            // out-params) is this export's own, the module-level safety contract,
            // forwarded verbatim.
            unsafe {
                with_source_string(source_ptr, source_len, out_len, out_status, |source| {
                    // only a formatter can answer the unspecified code, with the module
                    // grammar retried as a script
                    let reading = ffi_reading(
                        source_type,
                        dialect,
                        goal_allowed!($goalness),
                        Family::Format,
                    )?;
                    parse_format!($goalness, $lang, source, reading, |e| format!("{e:#}"))
                })
            }
        }
    };
}

lang_bindings!(
    nogoal,
    tsv_parse_svelte,
    tsv_parse_internal_svelte,
    tsv_parse_tape_svelte,
    tsv_format_svelte,
    tsv_svelte,
);
lang_bindings!(
    goal,
    tsv_parse_typescript,
    tsv_parse_internal_typescript,
    tsv_parse_tape_typescript,
    tsv_format_typescript,
    tsv_ts,
);
lang_bindings!(
    nogoal,
    tsv_parse_css,
    tsv_parse_internal_css,
    tsv_parse_tape_css,
    tsv_format_css,
    tsv_css,
);

//
// Memory Management
//

/// Free memory allocated by tsv_* functions, the tape exports' excepted.
///
/// # Safety
/// - `ptr` must be a pointer previously returned by a tsv_* function (never one from a
///   `tsv_parse_tape_*` export, whose payload `tsv_free_tape` frees)
/// - `len` must be the length written to `out_len` by that function
/// - Must be called exactly once per allocation
#[expect(
    unsafe_code,
    reason = "a C ABI export: unmangled, reclaiming a buffer from a raw pointer"
)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tsv_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        // SAFETY: the caller guarantees `ptr` / `len` are a pointer and length one
        // export returned, not yet freed: `bytes_to_ptr` leaked them from a
        // `Box<[u8]>` of exactly that length, so rebuilding the box is sound.
        unsafe {
            drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
        }
    }
}

/// Free a payload a `tsv_parse_tape_*` export returned — the tape, or its error payload.
///
/// # Safety
/// - `ptr` must be a pointer previously returned by a `tsv_parse_tape_*` function (never one
///   from another export, whose payload `tsv_free` frees)
/// - `len` must be the length written to `out_len` by that function
/// - Must be called exactly once per allocation
#[cfg(feature = "parse")]
#[expect(
    unsafe_code,
    reason = "a C ABI export: unmangled, reclaiming a buffer from a raw pointer"
)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tsv_free_tape(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        #[expect(
            clippy::cast_ptr_alignment,
            reason = "the pointer came from a `Box<[u32]>` (`words_to_ptr`), so it is 4-aligned"
        )]
        let words = ptr.cast::<u32>();
        // SAFETY: the caller guarantees `ptr` / `len` are a pointer and byte length a tape
        // export returned, not yet freed: `words_to_ptr` leaked them from a `Box<[u32]>`
        // of exactly `len.div_ceil(4)` words, so rebuilding the box is sound.
        unsafe {
            drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
                words,
                len.div_ceil(4),
            )));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The uniform signature of every return-pointer FFI entry point.
    type FfiFn = unsafe extern "C" fn(*const u8, usize, u32, u32, *mut usize, *mut u32) -> *mut u8;

    const MODULE: u32 = SOURCE_TYPE_MODULE;
    #[cfg(feature = "parse")]
    const SCRIPT: u32 = SOURCE_TYPE_SCRIPT;
    #[cfg(feature = "parse")]
    const UNSPECIFIED: u32 = SOURCE_TYPE_UNSPECIFIED;
    /// Not a code at all — the "unknown" probe, kept one past the last real one.
    #[cfg(feature = "parse")]
    const UNKNOWN: u32 = SOURCE_TYPE_UNSPECIFIED + 1;
    const TS: u32 = DIALECT_TS;
    #[cfg(all(feature = "format", feature = "parse"))]
    const JS: u32 = DIALECT_JS;

    /// [`call_raw_in`] as TypeScript.
    fn call_raw(f: FfiFn, bytes: &[u8], goal: u32) -> (u32, String) {
        call_raw_in(f, bytes, goal, TS)
    }

    /// Drive an FFI entry point end to end at `goal` and in `dialect`: pass the bytes, read the
    /// returned buffer back into a `String`, then free it via `tsv_free`,
    /// returning `(*out_status, payload)`. Every call exercises the real alloc →
    /// write `out_len`/`out_status` → free round-trip, so `tsv_free` is handed
    /// exactly the length the call reported — the pairing the ownership contract
    /// rests on.
    ///
    /// What that does **not** prove is that `out_len` is the length the payload
    /// actually has: the returned slice is *defined* by `out_len`, so any
    /// self-consistency check against it is a tautology. A too-large `out_len`
    /// reads past the allocation (UB, not a failed assertion) and a too-small one
    /// silently truncates; only the per-export tests below, which compare the
    /// payload to an expected exact string, can see either.
    ///
    /// Pins two things the status channel does contract for: `out_status` is
    /// written on **every** call (the `u32::MAX` sentinel below would survive an
    /// export that forgot), and an error status MUST carry an `{"error": …}`
    /// payload. The converse is deliberately unasserted — a success payload is
    /// arbitrary source text, and asserting it *isn't* an error object would
    /// rebuild the content sniff this channel exists to retire.
    #[expect(unsafe_code, reason = "drives a raw C ABI export and frees its buffer")]
    fn call_raw_in(f: FfiFn, bytes: &[u8], goal: u32, dialect: u32) -> (u32, String) {
        let mut out_len: usize = 0;
        // Never a valid status, so an export that writes neither out-param is a
        // failure here rather than an inherited verdict.
        let mut out_status: u32 = u32::MAX;
        // SAFETY: `bytes` is a live slice, readable for its length and unmutated for
        // the call (any bytes: invalid UTF-8 is reported, not assumed away); both
        // out-params are aligned live locals, disjoint from it.
        let ptr = unsafe {
            f(
                bytes.as_ptr(),
                bytes.len(),
                goal,
                dialect,
                &raw mut out_len,
                &raw mut out_status,
            )
        };
        assert!(!ptr.is_null(), "FFI returned a null pointer");
        // SAFETY: the call wrote `out_len` bytes starting at `ptr`.
        let out = unsafe { slice::from_raw_parts(ptr, out_len) };
        let s = std::str::from_utf8(out)
            .expect("FFI output must be valid UTF-8")
            .to_owned();
        // SAFETY: `ptr`/`out_len` came from the call above; freed exactly once.
        unsafe { tsv_free(ptr, out_len) };
        assert!(
            out_status == TSV_STATUS_OK || out_status == TSV_STATUS_ERROR,
            "out_status must be written on every call, got {out_status}"
        );
        if out_status == TSV_STATUS_ERROR {
            assert!(
                error_message(&s).is_some(),
                "error status without an `{{error}}` payload: {s}"
            );
        }
        (out_status, s)
    }

    /// The success path at Module goal: asserts [`TSV_STATUS_OK`], returns the payload.
    fn call(f: FfiFn, source: &str) -> String {
        call_goal(f, source, MODULE)
    }

    /// The success path at an explicit goal.
    fn call_goal(f: FfiFn, source: &str, goal: u32) -> String {
        let (status, out) = call_raw(f, source.as_bytes(), goal);
        assert_eq!(status, TSV_STATUS_OK, "expected success, got: {out}");
        out
    }

    /// The failure path at Module goal: asserts [`TSV_STATUS_ERROR`], returns the message.
    #[cfg(feature = "parse")]
    fn call_err(f: FfiFn, source: &str) -> String {
        call_err_goal(f, source, MODULE)
    }

    /// The failure path at an explicit goal.
    #[cfg(feature = "parse")]
    fn call_err_goal(f: FfiFn, source: &str, goal: u32) -> String {
        let (status, out) = call_raw(f, source.as_bytes(), goal);
        assert_eq!(status, TSV_STATUS_ERROR, "expected an error, got: {out}");
        error_message(&out).expect("checked by `call_raw`")
    }

    /// Return the `error` message if `output` is an `{"error": "..."}` object.
    fn error_message(output: &str) -> Option<String> {
        let value: serde_json::Value = serde_json::from_str(output).ok()?;
        value.get("error")?.as_str().map(str::to_owned)
    }

    // --- format: happy path (one per language exercises the macro expansion) ---

    #[test]
    #[cfg(feature = "format")]
    fn format_typescript_normalizes() {
        assert_eq!(call(tsv_format_typescript, "const   x=1"), "const x = 1;\n");
    }

    #[test]
    #[cfg(feature = "format")]
    fn format_css_normalizes() {
        assert_eq!(
            call(tsv_format_css, "a{color:red}"),
            "a {\n\tcolor: red;\n}\n"
        );
    }

    #[test]
    #[cfg(feature = "format")]
    fn format_svelte_normalizes() {
        assert_eq!(
            call(tsv_format_svelte, "<div   >x</div   >"),
            "<div>x</div>\n"
        );
    }

    // --- parse: returns a JSON AST keyed by `type`, no error ---

    #[test]
    #[cfg(feature = "parse")]
    fn parse_returns_json_ast() {
        // Annotate the array type so the fn items coerce to `FfiFn` (no casts).
        let cases: [(&str, FfiFn, &str); 3] = [
            ("typescript", tsv_parse_typescript, "const x = 1;\n"),
            ("svelte", tsv_parse_svelte, "<div>x</div>\n"),
            ("css", tsv_parse_css, "a {\n\tcolor: red;\n}\n"),
        ];
        for (label, f, src) in cases {
            let out = call(f, src);
            let value: serde_json::Value =
                serde_json::from_str(&out).unwrap_or_else(|e| panic!("{label}: not JSON: {e}"));
            assert!(
                value
                    .get("type")
                    .and_then(serde_json::Value::as_str)
                    .is_some(),
                "{label}: AST root missing a string `type` field: {out}"
            );
            // the span-only wire: offsets, never a line/column object
            assert!(
                !out.contains(r#""loc""#) && !out.contains(r#""name_loc""#),
                "{label}: the parse export emits the span-only wire: {out}"
            );
        }
    }

    // --- parse_tape: the writer's tape, in a word allocation ---

    /// [`call_tape_raw_in`] as TypeScript.
    #[cfg(feature = "parse")]
    fn call_tape_raw(f: FfiFn, bytes: &[u8], goal: u32) -> (u32, Vec<u8>) {
        call_tape_raw_in(f, bytes, goal, TS)
    }

    /// [`call_raw_in`] for a tape export: the payload's bytes, freed by `tsv_free_tape`, with
    /// the pointer's alignment checked — the word allocation is what lets a host view it.
    #[expect(unsafe_code, reason = "drives a raw C ABI export and frees its buffer")]
    #[cfg(feature = "parse")]
    fn call_tape_raw_in(f: FfiFn, bytes: &[u8], goal: u32, dialect: u32) -> (u32, Vec<u8>) {
        let mut out_len: usize = 0;
        let mut out_status: u32 = u32::MAX;
        // SAFETY: as in `call_raw` — a live slice, aligned disjoint out-params.
        let ptr = unsafe {
            f(
                bytes.as_ptr(),
                bytes.len(),
                goal,
                dialect,
                &raw mut out_len,
                &raw mut out_status,
            )
        };
        assert!(!ptr.is_null(), "FFI returned a null pointer");
        assert_eq!(ptr.align_offset(4), 0, "a tape payload is word-aligned");
        // SAFETY: the call wrote `out_len` bytes starting at `ptr`.
        let out = unsafe { slice::from_raw_parts(ptr, out_len) }.to_vec();
        // SAFETY: `ptr`/`out_len` came from a tape export above; freed exactly once.
        unsafe { tsv_free_tape(ptr, out_len) };
        assert!(
            out_status == TSV_STATUS_OK || out_status == TSV_STATUS_ERROR,
            "out_status must be written on every call, got {out_status}"
        );
        (out_status, out)
    }

    /// The tape a language's own wire writer writes for `source` into a sink of its own — what
    /// the tape export must hand back byte for byte.
    #[cfg(feature = "parse")]
    fn writer_tape(label: &str, source: &str) -> Vec<u8> {
        let mut sink = tsv_binding::tape::TapeSink::new();
        match label {
            "typescript" => {
                let ast = tsv_ts::__private::parse(source).unwrap();
                tsv_ts::__private::write_tape(&ast, source, &mut sink);
            }
            "css" => {
                let ast = tsv_css::__private::parse(source).unwrap();
                tsv_css::__private::write_tape(&ast, source, &mut sink);
            }
            _ => {
                let ast = tsv_svelte::__private::parse(source).unwrap();
                tsv_svelte::__private::write_tape(&ast, source, &mut sink);
            }
        }
        sink.finish_bytes().unwrap()
    }

    /// The tape export's payload is its language's own wire writer's tape (a transposed
    /// `lang_bindings!` invocation would write another language's), and its every error is the
    /// JSON export's own. The tape itself is graded against the transcoder by the tape gates.
    #[test]
    #[cfg(feature = "parse")]
    fn parse_tape_is_the_writers_tape_and_its_errors() {
        let cases: [(&str, FfiFn, FfiFn, &str, &str); 3] = [
            (
                "typescript",
                tsv_parse_typescript,
                tsv_parse_tape_typescript,
                "\u{FEFF}const é = 'x😀';",
                "const =",
            ),
            (
                "svelte",
                tsv_parse_svelte,
                tsv_parse_tape_svelte,
                "\u{FEFF}<div title=\"é\">x😀</div>",
                "<div {",
            ),
            (
                "css",
                tsv_parse_css,
                tsv_parse_tape_css,
                "\u{FEFF}a::before { content: 'é' }",
                "a {",
            ),
        ];
        for (label, json_fn, tape_fn, good, bad) in cases {
            let expected = writer_tape(label, good);
            let (status, tape) = call_tape_raw(tape_fn, good.as_bytes(), MODULE);
            assert_eq!(status, TSV_STATUS_OK, "{label}");
            assert_eq!(tape, expected, "{label}: the writer's tape");
            for (bytes, goal) in [
                (bad.as_bytes(), MODULE),
                (good.as_bytes(), UNSPECIFIED),
                (good.as_bytes(), UNKNOWN),
                (&b"\xff"[..], MODULE),
            ] {
                let (status, payload) = call_tape_raw(tape_fn, bytes, goal);
                assert_eq!(status, TSV_STATUS_ERROR, "{label}");
                assert_eq!(
                    error_message(std::str::from_utf8(&payload).unwrap()),
                    Some(call_err_bytes(json_fn, bytes, goal)),
                    "{label}: the JSON export's error"
                );
            }
        }
        let (status, _) = call_tape_raw(tsv_parse_tape_typescript, b"var await = 1;", SCRIPT);
        assert_eq!(
            status, TSV_STATUS_OK,
            "the script goal reaches the tape export"
        );
        let (status, _) = call_tape_raw(tsv_parse_tape_css, b"a {}", SCRIPT);
        assert_eq!(
            status, TSV_STATUS_ERROR,
            "a goalless language refuses the script code"
        );
        // an empty source is a tape too
        let (status, tape) = call_tape_raw(tsv_parse_tape_typescript, b"", MODULE);
        assert_eq!(status, TSV_STATUS_OK);
        assert_eq!(&tape[..4], b"TSVT");
    }

    /// [`call_err_goal`] over raw bytes.
    #[cfg(feature = "parse")]
    fn call_err_bytes(f: FfiFn, bytes: &[u8], goal: u32) -> String {
        let (status, out) = call_raw(f, bytes, goal);
        assert_eq!(status, TSV_STATUS_ERROR, "expected an error, got: {out}");
        error_message(&out).expect("checked by `call_raw`")
    }

    // --- parse_internal: empty payload on success, error status on failure ---

    #[test]
    #[cfg(feature = "parse")]
    fn parse_internal_empty_on_success() {
        assert_eq!(call(tsv_parse_internal_typescript, "const x = 1;\n"), "");
        assert_eq!(call(tsv_parse_internal_svelte, "<div>x</div>\n"), "");
        assert_eq!(call(tsv_parse_internal_css, "a {\n\tcolor: red;\n}\n"), "");
    }

    #[test]
    #[cfg(feature = "parse")]
    fn parse_internal_reports_errors() {
        // Cover the error arm of the internal-parse exports for all three
        // languages (success arm is covered above for all three). The empty
        // success payload is why this export needs the status word most: it
        // carries no shape a caller could read a verdict off.
        let cases: [(&str, FfiFn, &str); 3] = [
            ("typescript", tsv_parse_internal_typescript, "const ="),
            ("svelte", tsv_parse_internal_svelte, "<div {"),
            ("css", tsv_parse_internal_css, "a {"),
        ];
        for (label, f, src) in cases {
            assert!(
                !call_err(f, src).is_empty(),
                "{label}: expected a non-empty error message"
            );
        }
    }

    // --- the status word is the verdict, not the payload's text ---

    #[test]
    #[cfg(feature = "format")]
    fn success_status_survives_an_error_shaped_payload() {
        // A successful format whose output carries the error envelope's text
        // verbatim. The verdict must still be OK, because it comes from
        // `out_status` and nothing reads the bytes.
        //
        // ⚠️ This is NOT a counterexample to the retired `{"error"` prefix sniff
        // — that sniff would also have called this a success, since the output
        // starts `const`. No counterexample exists to write: see
        // `no_format_output_can_open_the_error_envelope` below for why, and why
        // that is exactly the problem.
        let (status, out) = call_raw(
            tsv_format_typescript,
            br#"const s = "{\"error\": \"not really\"}";"#,
            MODULE,
        );
        assert_eq!(status, TSV_STATUS_OK, "formatting succeeded: {out}");
        assert_eq!(
            out, "const s = '{\"error\": \"not really\"}';\n",
            "the envelope text must survive into the payload verbatim"
        );
    }

    #[test]
    #[cfg(feature = "format")]
    fn no_format_output_can_open_the_error_envelope() {
        // Why the retired sniff was sound, and why soundness on those terms was
        // the reason to retire it.
        //
        // `{"error"` can only OPEN a formatted document through a Svelte mustache
        // (a `{` at TS statement position is a block; CSS has no such form). And
        // a mustache's string comes back single-quoted, because `singleQuote` is
        // on and `error` needs no escaping — so the envelope is unreachable at
        // position 0. That is a correctness property of the FFI error channel
        // resting on a *style* setting, over a channel that otherwise carries
        // arbitrary formatted source. Flip the quote preference and the old sniff
        // starts scoring successful formats as refusals; the status word does not
        // care either way.
        assert_eq!(call(tsv_format_svelte, "{\"error\"}"), "{'error'}\n");
        // The one spelling that keeps its double quotes — a single quote inside
        // the string — cannot spell `error` and so still can't open the envelope.
        assert_eq!(call(tsv_format_svelte, "{\"err'or\"}"), "{\"err'or\"}\n");
    }

    // --- the goal axis: script accepts `await` as an identifier, module rejects ---

    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn typescript_goal_switches_await() {
        // `await` is an ordinary identifier at Script goal, reserved at Module goal.
        let src = "var await = 1;\n";
        call_goal(tsv_parse_typescript, src, SCRIPT);
        call_err_goal(tsv_parse_typescript, src, MODULE);
        // parse_internal's payload is empty either way — only the status differs.
        assert_eq!(call_goal(tsv_parse_internal_typescript, src, SCRIPT), "");
        call_err_goal(tsv_parse_internal_typescript, src, MODULE);
        // The format twin: the goal shapes the parse the formatter runs.
        assert_eq!(
            call_goal(tsv_format_typescript, "var   await=1", SCRIPT),
            "var await = 1;\n"
        );
        call_err_goal(tsv_format_typescript, src, MODULE);
    }

    /// Every export of one goalless language, so a refusal lost on a single
    /// generated entry point can't hide behind its siblings.
    ///
    /// Returned as a fresh array per language rather than one flat table because
    /// each export takes its own source.
    #[cfg(all(feature = "format", feature = "parse"))]
    fn goalless_exports(language: &str) -> [(&'static str, FfiFn); 3] {
        assert!(language == "svelte" || language == "css", "{language}");
        if language == "svelte" {
            [
                ("parse", tsv_parse_svelte),
                ("parse_internal", tsv_parse_internal_svelte),
                ("format", tsv_format_svelte),
            ]
        } else {
            [
                ("parse", tsv_parse_css),
                ("parse_internal", tsv_parse_internal_css),
                ("format", tsv_format_css),
            ]
        }
    }

    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn unknown_goal_code_is_rejected() {
        // Never a silent Script (or Module) default — and the refusal is the
        // CODE's, not the language's, so a goalless language owes it too (its own
        // `only supported for TypeScript` message covers code 1 alone).
        //
        // The EXPECTATION the message names is the CALL's own, which is the half a
        // shared string would get wrong twice over: a goalless language must not be
        // told `1 = script` would have worked, and a parse export must not be told
        // `2 = unspecified` would have — each is exactly the code its own arm above
        // refuses.
        let ts: [(&str, FfiFn); 2] = [
            ("parse", tsv_parse_typescript),
            ("parse_internal", tsv_parse_internal_typescript),
        ];
        for (op, f) in ts {
            let msg = call_err_goal(f, "var x = 1;\n", UNKNOWN);
            assert!(msg.contains("invalid source type code 3"), "{op}: {msg}");
            assert!(
                msg.contains("1 = script"),
                "{op}: TypeScript may take a script goal: {msg}"
            );
            assert!(
                !msg.contains("unspecified"),
                "{op}: a parse export must not be offered the unspecified code: {msg}"
            );
        }
        let msg = call_err_goal(tsv_format_typescript, "var x = 1;\n", UNKNOWN);
        assert!(msg.contains("invalid source type code 3"), "{msg}");
        assert!(
            msg.contains("1 = script") && msg.contains("2 = unspecified"),
            "a TypeScript format export takes every code: {msg}"
        );
        for (language, src) in [
            ("svelte", "<div>x</div>\n"),
            ("css", "a {\n\tcolor: red;\n}\n"),
        ] {
            for (op, f) in goalless_exports(language) {
                let msg = call_err_goal(f, src, UNKNOWN);
                assert!(
                    msg.contains("invalid source type code 3"),
                    "{language} {op}: {msg}"
                );
                assert!(
                    !msg.contains("script"),
                    "{language} {op}: a goalless language must not be offered a script goal: {msg}"
                );
            }
        }
    }

    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn the_unspecified_code_is_format_only_and_falls_back() {
        // Code 2 says the caller named no source type. Only a formatter has an
        // answer for that — the module grammar, retried as a script — so the parse
        // exports refuse it while every format export takes it, goal axis or not.
        let parse_exports: [(&str, FfiFn); 2] = [
            ("parse", tsv_parse_typescript),
            ("parse_internal", tsv_parse_internal_typescript),
        ];
        for (op, f) in parse_exports {
            let msg = call_err_goal(f, "var x = 1;\n", UNSPECIFIED);
            assert!(msg.contains("only supported for format"), "{op}: {msg}");
        }
        // The fallback itself: script-only source, no source type named.
        assert_eq!(
            call_goal(tsv_format_typescript, "var   await=1", UNSPECIFIED),
            "var await = 1;\n"
        );
        // A module-valid source is never reinterpreted — same output as code 0.
        assert_eq!(
            call_goal(tsv_format_typescript, "export const   x=1", UNSPECIFIED),
            call_goal(tsv_format_typescript, "export const   x=1", MODULE)
        );
        // Named exactly, the module grammar still refuses the script-only source.
        let msg = call_err_goal(tsv_format_typescript, "var   await=1", MODULE);
        assert!(
            msg.contains("await"),
            "an exact source type has no retry: {msg}"
        );
        // A goalless language has no fallback to run, but "none named" is still a
        // thing a caller can say to it.
        for (language, src) in [
            ("svelte", "<div>x</div>\n"),
            ("css", "a {\n\tcolor: red;\n}\n"),
        ] {
            let (_, f) = goalless_exports(language)[2];
            assert_eq!(
                call_goal(f, src, UNSPECIFIED),
                call_goal(f, src, MODULE),
                "{language} format: the unspecified code is inert without a goal axis"
            );
        }
    }

    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn goalless_languages_reject_a_script_goal() {
        // Svelte hard-wires Module and CSS has no goal, so `1` asks for something
        // that cannot be honored — the caller is told rather than silently served
        // a Module parse. The same stance `tsv_wasm`'s `wasm_source_type` takes.
        //
        // Every export, not one per language: each is a separately generated
        // entry point that calls `ffi_source_type` on its own line, so a refusal can be
        // lost on exactly one of them.
        for (language, src) in [
            ("svelte", "<div>x</div>\n"),
            ("css", "a {\n\tcolor: red;\n}\n"),
        ] {
            for (op, f) in goalless_exports(language) {
                let msg = call_err_goal(f, src, SCRIPT);
                assert!(
                    msg.contains("only supported for TypeScript"),
                    "{language} {op}: {msg}"
                );
                // Module is the one code they accept.
                call_goal(f, src, MODULE);
            }
        }
    }

    // --- the dialect: JS and TypeScript read one text apart ---

    /// Every TypeScript export reads the source in the dialect its code names.
    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn every_typescript_export_reads_the_dialect_named() {
        let source = "f(a<b, c>(d))";
        for goal in [MODULE, SCRIPT, UNSPECIFIED] {
            let format =
                |dialect| call_raw_in(tsv_format_typescript, source.as_bytes(), goal, dialect);
            assert_eq!(
                format(JS),
                (TSV_STATUS_OK, "f(a < b, c > d);\n".to_string())
            );
            assert_eq!(format(TS), (TSV_STATUS_OK, "f(a<b, c>(d));\n".to_string()));
        }
        let wire = |dialect| {
            let (status, wire) =
                call_raw_in(tsv_parse_typescript, source.as_bytes(), MODULE, dialect);
            assert_eq!(status, TSV_STATUS_OK, "{wire}");
            wire.matches("BinaryExpression").count()
        };
        assert_eq!((wire(JS), wire(TS)), (2, 0));
        let tape = |dialect| {
            call_tape_raw_in(
                tsv_parse_tape_typescript,
                source.as_bytes(),
                MODULE,
                dialect,
            )
        };
        let ((js_status, js), (ts_status, ts)) = (tape(JS), tape(TS));
        assert_eq!((js_status, ts_status), (TSV_STATUS_OK, TSV_STATUS_OK));
        assert_eq!(ts, writer_tape("typescript", source));
        assert_ne!(js, ts, "the tape export reads the dialect");
        // parse_internal hands nothing back, so ask it of a text TypeScript refuses
        let js_alone = b"f(a < b, c >\n d);";
        let internal =
            |dialect| call_raw_in(tsv_parse_internal_typescript, js_alone, MODULE, dialect).0;
        assert_eq!(
            (internal(JS), internal(TS)),
            (TSV_STATUS_OK, TSV_STATUS_ERROR)
        );
    }

    /// A dialect code naming nothing is refused by every export, and `1 = js` by every export
    /// of a language with no dialect to choose. The source type's own refusal comes first.
    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn a_dialect_code_that_cannot_be_honored_is_refused() {
        const JS_REFUSED: &str =
            "dialect code 1 (js) is only supported for TypeScript (expected 0 = ts)";
        let refusal = |f, tape: bool, source: &str, goal, dialect| {
            let source = source.as_bytes();
            let (status, payload) = if tape {
                let (status, payload) = call_tape_raw_in(f, source, goal, dialect);
                (
                    status,
                    String::from_utf8(payload).expect("an error payload is JSON"),
                )
            } else {
                call_raw_in(f, source, goal, dialect)
            };
            assert_eq!(status, TSV_STATUS_ERROR, "{payload}");
            error_message(&payload).expect("an error payload")
        };
        let typescript: [(FfiFn, bool); 4] = [
            (tsv_parse_typescript, false),
            (tsv_parse_internal_typescript, false),
            (tsv_parse_tape_typescript, true),
            (tsv_format_typescript, false),
        ];
        for (f, tape) in typescript {
            for unknown in [2, 3, u32::MAX] {
                assert_eq!(
                    refusal(f, tape, "a;", MODULE, unknown),
                    format!("invalid dialect code {unknown} (expected 0 = ts or 1 = js)")
                );
            }
            assert!(refusal(f, tape, "a;", UNKNOWN, 2).starts_with("invalid source type code 3"));
        }
        let tapes: [(&str, FfiFn); 2] = [
            ("svelte", tsv_parse_tape_svelte),
            ("css", tsv_parse_tape_css),
        ];
        for (language, tape_fn) in tapes {
            let exports = goalless_exports(language)
                .map(|(_, f)| (f, false))
                .into_iter()
                .chain([(tape_fn, true)]);
            for (f, tape) in exports {
                assert_eq!(refusal(f, tape, "", MODULE, JS), JS_REFUSED, "{language}");
                assert_eq!(
                    refusal(f, tape, "", MODULE, 2),
                    "invalid dialect code 2 (expected 0 = ts)",
                    "{language}"
                );
            }
        }
    }

    // --- a panic inside a call is reported, and the thread still formats after it ---

    /// The contract `tsv_napi` proves end to end through its `panic_probe` export,
    /// held here at this crate's own boundary: a panic inside `f` (the dev profile
    /// unwinds) yields `TSV_STATUS_ERROR` with the `panic: …` envelope, both
    /// out-params written exactly as on any other error, and the next call on the
    /// same thread succeeds. The stores do not survive: `with_stores` had taken them
    /// out of their slot for the call, so the unwind drops them and leaves the
    /// slot empty, and the next call builds fresh ones. (Take/park is what keeps the
    /// slot usable after a WASM *trap*, which no native test can raise; under an unwind
    /// a held borrow guard would have been released too.)
    #[test]
    #[expect(unsafe_code, reason = "drives the raw helper and frees its buffer")]
    #[cfg(feature = "format")]
    fn a_panicking_call_reports_and_leaves_the_thread_usable() {
        let source = "const   x=1";
        let mut out_len: usize = 0;
        let mut out_status: u32 = u32::MAX;
        // SAFETY: `source` is a live `&str`; both out-params are live locals.
        let ptr = unsafe {
            with_source_string::<_, Vec<u8>>(
                source.as_ptr(),
                source.len(),
                &raw mut out_len,
                &raw mut out_status,
                |_| -> Result<Vec<u8>, String> {
                    tsv_ts::__private::with_stores(|_stores| panic!("boom inside the stores"))
                },
            )
        };
        assert!(!ptr.is_null());
        // SAFETY: the call wrote `out_len` bytes at `ptr`; freed exactly once below.
        let out = unsafe { slice::from_raw_parts(ptr, out_len) };
        let rendered = std::str::from_utf8(out).expect("utf-8").to_owned();
        // SAFETY: `ptr`/`out_len` came from the call above, and `out` (the last
        // borrow of the buffer) is not used past this line.
        unsafe { tsv_free(ptr, out_len) };
        assert_eq!(out_status, TSV_STATUS_ERROR);
        assert_eq!(
            error_message(&rendered).as_deref(),
            Some("panic: boom inside the stores")
        );

        // the same thread formats normally afterwards, through the real export
        assert_eq!(call(tsv_format_typescript, source), "const x = 1;\n");
    }

    // --- multibyte sources survive the UTF-8 / char-offset marshalling boundary ---

    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn parse_and_format_preserve_multibyte_source() {
        let src = "const x = '€🦀';\n";
        call(tsv_parse_typescript, src);
        let formatted = call(tsv_format_typescript, src);
        assert!(
            formatted.contains("€🦀"),
            "multibyte content lost: {formatted}"
        );
        // Re-formatting is stable (idempotent) across the boundary.
        assert_eq!(call(tsv_format_typescript, &formatted), formatted);
    }

    // --- error path: invalid syntax surfaces as an error status (and still frees) ---

    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn invalid_syntax_reports_an_error() {
        let cases: [(&str, FfiFn, FfiFn, &str); 3] = [
            (
                "typescript",
                tsv_parse_typescript,
                tsv_format_typescript,
                "const =",
            ),
            ("css", tsv_parse_css, tsv_format_css, "a {"),
            ("svelte", tsv_parse_svelte, tsv_format_svelte, "<div {"),
        ];
        for (label, parse_fn, format_fn, src) in cases {
            assert!(
                !call_err(parse_fn, src).is_empty(),
                "{label} parse: expected an error message for {src:?}"
            );
            assert!(
                !call_err(format_fn, src).is_empty(),
                "{label} format: expected an error message for {src:?}"
            );
        }
    }

    /// A format's parse reads the CR-folded text, yet its error names the caller's own
    /// line and column, and the message is the parse's. A lone CR in a Svelte document is
    /// the input that tells the two texts apart: folded, it is a line break the document
    /// does not count.
    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn format_error_reports_the_sources_own_point() {
        let src = "<p>a\rb</p>\n{a +}";
        let format_err = call_err(tsv_format_svelte, src);
        assert!(format_err.contains("\n2:5 {a +}\n"), "{format_err}");
        assert_eq!(format_err, call_err(tsv_parse_svelte, src));
    }

    // --- invalid UTF-8 is reported, not a crash (module safety contract) ---

    #[test]
    #[cfg(feature = "format")]
    fn invalid_utf8_returns_error() {
        // 0xFF is never valid in UTF-8.
        let (status, out) = call_raw(tsv_format_typescript, &[b'a', 0xFF, b'b'], MODULE);
        assert_eq!(status, TSV_STATUS_ERROR);
        let msg = error_message(&out).expect("checked by `call_raw`");
        assert!(
            msg.starts_with("Invalid UTF-8"),
            "expected a UTF-8 error, got: {msg}"
        );
    }

    // --- empty input formats to empty output and round-trips through free ---

    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn empty_input_is_handled() {
        // Format of empty input is empty for every language.
        assert_eq!(call(tsv_format_typescript, ""), "");
        assert_eq!(call(tsv_format_css, ""), "");
        assert_eq!(call(tsv_format_svelte, ""), "");
        // Parse of empty input succeeds (a valid root) for every language.
        let parsers: [FfiFn; 3] = [tsv_parse_typescript, tsv_parse_css, tsv_parse_svelte];
        for f in parsers {
            call(f, "");
        }
    }

    // --- null source pointer: (null, 0) is the empty source; (null, n>0) errors ---

    #[test]
    #[expect(unsafe_code, reason = "drives a raw C ABI export and frees its buffer")]
    #[cfg(feature = "format")]
    fn null_source_pointer_is_handled() {
        let mut out_len: usize = 0;
        let mut out_status: u32 = u32::MAX;
        // (null, 0) — the empty source, as FFI hosts commonly pass it (e.g.
        // Deno's `UnsafePointer.of` on an empty typed array is null). Formats
        // to empty output, success status.
        // SAFETY: `with_extracted_source` short-circuits on a zero length before any
        // read; both out-params are live locals.
        let ptr = unsafe {
            tsv_format_typescript(
                std::ptr::null(),
                0,
                MODULE,
                TS,
                &raw mut out_len,
                &raw mut out_status,
            )
        };
        assert!(!ptr.is_null(), "FFI returned a null pointer");
        // SAFETY: the call returned a non-null pointer (asserted above) to the
        // `out_len` bytes it wrote.
        let out = unsafe { slice::from_raw_parts(ptr, out_len) };
        assert_eq!(out, b"", "(null, 0) must format as the empty source");
        assert_eq!(out_status, TSV_STATUS_OK);
        // SAFETY: `ptr`/`out_len` came from the call above; freed exactly once.
        unsafe { tsv_free(ptr, out_len) };

        // (null, n>0) — an invalid buffer; must report an error, not UB.
        // SAFETY: the null check precedes any read of the (bogus) 5 bytes; both
        // out-params are live locals.
        let ptr = unsafe {
            tsv_format_typescript(
                std::ptr::null(),
                5,
                MODULE,
                TS,
                &raw mut out_len,
                &raw mut out_status,
            )
        };
        assert!(!ptr.is_null(), "FFI returned a null pointer");
        // SAFETY: the call returned a non-null pointer (asserted above) to the
        // `out_len` bytes of its error payload.
        let out = unsafe { slice::from_raw_parts(ptr, out_len) };
        assert_eq!(out_status, TSV_STATUS_ERROR);
        let msg = error_message(std::str::from_utf8(out).expect("error JSON is UTF-8"))
            .expect("expected an error object");
        assert!(
            msg.contains("Null source pointer"),
            "expected a null-pointer error, got: {msg}"
        );
        // SAFETY: `ptr`/`out_len` came from the call above; freed exactly once,
        // after the last read of `out`.
        unsafe { tsv_free(ptr, out_len) };
    }

    // --- tsv_free tolerates null / zero-length (documented no-op) ---

    #[test]
    #[expect(unsafe_code, reason = "calls the raw C ABI free")]
    fn tsv_free_null_and_zero_are_noops() {
        // SAFETY: null and zero-length are `tsv_free`'s explicit no-op cases, which
        // touch no memory.
        unsafe {
            tsv_free(std::ptr::null_mut(), 0);
            tsv_free(std::ptr::null_mut(), 8);
            tsv_free(std::ptr::dangling_mut(), 0);
        }
    }
}
