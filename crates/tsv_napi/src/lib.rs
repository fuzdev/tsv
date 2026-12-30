//! N-API bindings for tsv (Node.js / Bun).
//!
//! The Node-runtime sibling of [`tsv_ffi`](../tsv_ffi) (the Deno/C-FFI path) and
//! [`tsv_wasm`](../tsv_wasm) (the universal WASM path). napi-rs marshals the
//! JS string into a Rust `String` and the returned `String` back out, so there
//! are no raw pointers and no manual free — the cleanest of the three bindings.
//!
//! The parse crosses the boundary as the tape, `parse_tape_<lang>`: the binary parse wire
//! (`docs/tape_format.md`) of the span-only wire every binding emits — `start`/`end` offsets,
//! no per-node `loc` — written by the language crate's wire writer straight into words, which
//! the `@fuzdev/tsv` loader decodes into objects (and whose `{locations: true}` reconstructs
//! `loc` in JS), rather than an object graph built node by node across the boundary. No export
//! emits the JSON wire: the CLI, the C FFI and the Rust API keep it.
//! `format_<lang>` returns the formatted source directly. A failure the source causes — a
//! parse failure, a format's refusal — is RETURNED in the product's place as a plain
//! `{ok: false, error}` object (`Failure::Returned`), no `Error` built and nothing thrown;
//! an engine failure with no point (an argument refusal, the size cap, a tape the sink
//! refuses) still throws (`napi::Error`). `parse_internal_<lang>` parses without converting
//! (benchmark-only, AST kept live via `black_box`; compiled only under the `bench` feature,
//! which no shipped build enables). `parse_tape_<lang>` copies the tape's words into a
//! `Buffer` the caller passes when it holds them, returning their count, else into a fresh
//! `Uint32Array` the engine owns (4-aligned by type) — the npm loader passes one buffer it
//! reuses and its `parse_<lang>` decodes the words at once. A copy, not an external buffer:
//! an external buffer's finalizer runs only once the event loop turns, so a synchronous loop
//! of parses would hold every tape it made until it yielded, out of reach of the garbage
//! collector.
//!
//! **Panic contract**: every export runs its body through [`catch_panic`], and the
//! addon builds with the workspace `napi` profile (`release` + `panic =
//! "unwind"`), so a Rust panic — always a tsv bug — surfaces as a thrown JS
//! `Error` whose message is `panic: <payload>`, the text the C FFI reports
//! (`tsv_binding::format_panic`), rather than aborting the host process, and the
//! per-thread doc arena and stores stay usable afterwards (each slot's take/park —
//! `tsv_lang`'s `with_doc_arena` for the doc arena, the language crates' `with_stores` for the stores —
//! leaves it empty while a call runs, so unwind and abort converge on the same state).
//! Each export also carries `#[napi(catch_unwind)]`, the backstop for a panic in
//! napi-rs's own conversions. Neither catch is reachable without the unwinding
//! profile — both halves are required. Stack overflow is NOT catchable and still
//! aborts the host.
//!
//! Built as a `cdylib` and loaded by Node as a `.node` addon. The `format`,
//! `parse`, `strip` and `imports` cargo features gate which entry points are emitted
//! (mirrors `tsv_wasm`; `tsv_ffi` has the first two).

#[cfg(any(feature = "bench", feature = "format"))]
use napi::bindgen_prelude::Undefined;
use napi::bindgen_prelude::{Either, JsObjectValue, Object};
use napi::{Env, JsValue};
use napi_derive::napi;
// The per-thread reusable doc arena lives in `tsv_lang` (`tsv_lang::doc::arena::with_doc_arena`,
// reached through `tsv_binding`'s `parse_format!` — see the arena module's docs for the reuse
// rationale + soundness). The goal-axis macros and every export body (`parse_tape!`,
// `parse_internal!`, `parse_format!`, `parse_imports_json!`) come from `tsv_binding`, so the
// bindings share ONE definition of which languages have a goal and of what each export does,
// rather than hand-synced copies.
#[cfg(feature = "parse")]
use napi::bindgen_prelude::{BufferSlice, Uint32ArraySlice, Unknown};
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
// a TypeScript one. Named through `tsv_ts`, as this crate's own `tsv_lang` edge is the panic
// probe's alone.
#[cfg(feature = "_internal_exports")]
use tsv_ts::Error;
use tsv_ts::{ErrorReport, WirePoint};

/// Decode the optional `sourceType` argument (`"script"` / `"module"`); omitted,
/// `undefined` or `null` stays **unset** (napi-rs reads both as `None`).
///
/// `allowed` is the language's goal axis ([`goal_allowed!`]). A source type
/// against a language that has none is an **error**, not a silent Module: Svelte
/// hard-wires `Module` and CSS has no goal, so a caller passing one asked for
/// something that cannot be honored and must be told — the same stance
/// `tsv_wasm`'s flat exports and the npm facade's options reader take.
///
/// What an unset one means is the caller's: the parse exports read it as `Module`
/// (their wire's `Program.sourceType` is a claim one settled grammar has to
/// produce), the format exports, the strip and the imports parse as "none named", which
/// `tsv_ts::__private::parse_or_fallback_into` answers with the module grammar retried as
/// a script.
#[cfg(feature = "_internal_exports")]
fn napi_source_type(
    source_type: Option<String>,
    allowed: bool,
    family: Family,
) -> Result<Option<tsv_ts::Goal>, Failure> {
    // the refusal names the export family, as the npm facade's options reader and
    // `tsv_wasm` spell it — this addon is published on its own (`@fuzdev/tsv-<triple>`),
    // so it says the whole sentence itself
    tsv_binding::decode_source_type(source_type.as_deref(), allowed, family, |source_type| {
        source_type.parse::<tsv_ts::Goal>().ok()
    })
    .map_err(Failure::Plain)
}

/// Decode an export's optional `sourceType` ([`napi_source_type`]) and `dialect` (`"js"` /
/// `"ts"`) arguments into how its source is read. An omitted dialect is TypeScript; one named
/// for a language with no goal axis is refused, as a source type is.
#[cfg(any(feature = "parse", feature = "format", feature = "imports"))]
fn napi_reading(
    source_type: Option<String>,
    dialect: Option<String>,
    allowed: bool,
    family: Family,
) -> Result<Reading, Failure> {
    let goal = napi_source_type(source_type, allowed, family)?;
    let dialect = tsv_binding::decode_dialect(dialect.as_deref(), allowed, family, |dialect| {
        dialect.parse::<Dialect>().ok()
    })
    .map_err(Failure::Plain)?
    .unwrap_or_default();
    Ok(Reading { goal, dialect })
}

/// What an export's engine half ends on when it has no product, before it meets the JS
/// boundary — split from the JS value because building that value takes an `Env`, and the
/// engine half (each language's `engine` module) runs without one, which is what lets the
/// in-crate tests drive it.
#[derive(Debug, PartialEq, Eq)]
enum Failure {
    /// An argument refusal or an internal failure — a source type the export cannot take, a source
    /// over the size cap, a tape the sink refused: THROWN as a plain `Error` carrying this message.
    Plain(String),
    /// A failure the source causes, RETURNED as `{ok: false, error}`: `kind` `'parse'` (a
    /// syntax error), `'too_deep'` (a source past the depth limits), or `'refused'` (a format's
    /// refusal of a source that parses, or a strip refusal, with its `construct`, the
    /// construct's wire name — `tsv_ts::StripRefusedConstruct::as_str`) — named by
    /// `tsv_binding::failure_kind` — over the report's message, frame and span.
    Returned {
        kind: &'static str,
        construct: Option<&'static str>,
        report: ErrorReport,
    },
}

impl Failure {
    /// A parse error: a pointed one returned with its report, its kind named by
    /// `tsv_binding::failure_kind`, and the positionless one (a source over the size cap)
    /// thrown.
    #[cfg(feature = "_internal_exports")]
    fn parse(e: &Error) -> Self {
        match e.to_report() {
            Some(report) => Failure::Returned {
                kind: tsv_binding::failure_kind(report.kind),
                construct: None,
                report,
            },
            None => Failure::Plain(format!("{e:#}")),
        }
    }

    /// The text a caller reads: a plain error's own, a returned failure's message and
    /// frame as the native CLI prints them.
    #[cfg(all(test, feature = "parse"))]
    fn message(&self) -> String {
        match self {
            Failure::Plain(message) => message.clone(),
            Failure::Returned { report, .. } => format!("{}\n{}", report.message, report.frame),
        }
    }

    /// The value the export hands back in its product's place: `{ok: false, error}` for a
    /// returned failure ([`failure_result`]), and a thrown `Error` for a plain one
    /// ([`plain_error`]). Were building the failure object to fail, the failure is thrown
    /// instead, as a plain error carrying its message and frame — the text a caller would
    /// have read off the object — rather than napi-rs's own error about the object.
    fn into_napi(self, env: &Env) -> napi::Result<Object<'_>> {
        match self {
            Failure::Plain(message) => Err(plain_error(*env, &message)),
            Failure::Returned {
                kind,
                construct,
                report,
            } => failure_result(env, kind, construct, &report)
                .map_err(|_| plain_error(*env, &format!("{}\n{}", report.message, report.frame))),
        }
    }
}

/// The `{ok: false, error}` result a failure is returned as, its `error` a plain object
/// with own `kind`, `construct` (a strip refusal's alone), `message` (the report's), `frame`,
/// `start`, `end` and `loc: {start: {line, column}, end: {line, column}}` — the span in the
/// document's wire coordinates, shaped as a wire node's. The npm facade (`npm/api.js`'s
/// `read_failure`) checks this shape and hands the caller a copy of it, key for key, so the
/// shape is its contract, shared with `tsv_wasm` (whose setters run in this order, so the two
/// objects' keys read alike).
fn failure_result<'env>(
    env: &'env Env,
    kind: &str,
    construct: Option<&str>,
    report: &ErrorReport,
) -> napi::Result<Object<'env>> {
    let mut error = Object::new(env)?;
    error.set("kind", kind)?;
    if let Some(construct) = construct {
        error.set("construct", construct)?;
    }
    error.set("message", report.message.as_str())?;
    error.set("frame", report.frame.as_str())?;
    error.set("start", report.start.offset)?;
    error.set("end", report.end.offset)?;
    let mut loc = Object::new(env)?;
    loc.set("start", position(env, report.start)?)?;
    loc.set("end", position(env, report.end)?)?;
    error.set("loc", loc)?;
    let mut result = Object::new(env)?;
    result.set("ok", false)?;
    result.set("error", error)?;
    Ok(result)
}

/// A point's `{line, column}`, the wire's `Position`.
fn position(env: &Env, point: WirePoint) -> napi::Result<Object<'_>> {
    let mut position = Object::new(env)?;
    position.set("line", point.line)?;
    position.set("column", point.column)?;
    Ok(position)
}

/// A plain JS `Error` carrying `message`, as a `napi::Error` that throws that very object.
///
/// Its own keys are exactly what `tsv_wasm` throws: none. `Env::create_error` sets an own
/// enumerable `code` (the status, `'GenericFailure'`) that a WASM engine's `Error` never
/// carries, and the error passes through the facade as the same object, so the `code` is
/// deleted — a package swap must not change what a caller's `Object.keys` reads. Were
/// building it to fail, the message still throws, through napi-rs's own error.
fn plain_error(env: Env, message: &str) -> napi::Error {
    let built = env
        .create_error(napi::Error::from_reason(message))
        .and_then(|mut error| {
            error.delete_named_property("code")?;
            Ok(napi::Error::from(error.to_unknown()))
        });
    built.unwrap_or_else(|_| napi::Error::from_reason(message))
}

/// Run an export's whole body, a caught panic thrown as `panic: <payload>`
/// (`tsv_binding::format_panic`, the text `tsv_ffi` reports), so a caller that classifies a
/// failure as a crash reads one prefix from either native binding. Every `#[napi]` export
/// in this crate calls it around everything it does, so a panic anywhere in tsv's code
/// reaches the host as that text.
///
/// The thrown error is what napi-rs builds from a `napi::Error`: an `Error` whose own
/// `code` is `'GenericFailure'`, as the `#[napi(catch_unwind)]` attribute's own catch
/// builds it. Only the message differs from that catch's, which takes the bare payload
/// (and `panic from Rust code: …` for a non-string one); the attribute stays on every
/// export as the backstop for a panic in napi-rs's own argument and return conversions,
/// outside this catch. Both need the unwinding profile (`napi`, or `corpus` for the
/// corpus tools' build): under an aborting one neither is reachable.
///
/// `AssertUnwindSafe`: the per-thread doc arena and stores recover by construction (their
/// take/park), and an `IgnoreStack` method that panics part way through a push leaves
/// that stack as the panic left it, as the attribute's catch did. A panic is a tsv bug
/// either way, reported rather than repaired.
fn catch_panic<T>(body: impl FnOnce() -> napi::Result<T>) -> napi::Result<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)).unwrap_or_else(|payload| {
        Err(napi::Error::from_reason(tsv_binding::format_panic(
            &*payload,
        )))
    })
}

/// An engine export's body over its engine half (see `lang_bindings!`): the product, or the
/// failure handed back in its place ([`Failure::into_napi`]), with a panic caught by
/// [`catch_panic`].
#[cfg(feature = "_internal_exports")]
fn engine_export<T>(
    env: &Env,
    engine: impl FnOnce() -> Result<T, Failure>,
) -> napi::Result<Either<T, Object<'_>>> {
    catch_panic(|| match engine() {
        Ok(product) => Ok(Either::A(product)),
        Err(failure) => failure.into_napi(env).map(Either::B),
    })
}

/// Hands a tape's words to JS: written into `into` when it holds them all, returning their
/// count as a number (the bytes past them are left as they were), else copied into a fresh
/// `Uint32Array` the engine owns. The caller's buffer is read only during this synchronous call,
/// so its words are the tape only until the caller's next one. The write is bytewise, so any
/// byte offset serves; a buffer over shared memory is the caller's to keep still, and the loader
/// passes none.
#[cfg(feature = "parse")]
fn hand_over_tape<'env>(
    env: &'env Env,
    words: &[u32],
    into: Option<BufferSlice<'_>>,
) -> napi::Result<Unknown<'env>> {
    if let Some(mut into) = into
        && let Some(bytes) = into.get_mut(..size_of_val(words))
        && let Ok(count) = u32::try_from(words.len())
    {
        for (slot, word) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(words) {
            *slot = word.to_ne_bytes();
        }
        return Ok(env.create_uint32(count)?.to_unknown());
    }
    Ok(Uint32ArraySlice::copy_from(env, words)?.to_unknown())
}

/// A tape the sink refused, thrown as a plain `Error`: a tape the writers write is refused only
/// on size (a source too long for the tape's signed string offsets), or for a writer bug the
/// sink caught.
#[cfg(feature = "parse")]
fn tape_failure(e: tsv_binding::tape::SinkError) -> Failure {
    Failure::Plain(tsv_binding::tape::tape_failure_message(e))
}

/// Generate `parse_internal_<lang>` (under `bench`) / `parse_tape_<lang>` / `format_<lang>` N-API
/// functions for one language module. The `js_name` literals keep the JS export names snake_case for parity
/// with `tsv_wasm` (napi-rs would otherwise camelCase them).
///
/// Each export is two halves: the engine work, in a module named for the language
/// (`$engine`), returning a [`Failure`] — what the in-crate tests drive, since they
/// cannot construct an `Env` — and the `#[napi]` wrapper, which takes the `Env` napi-rs
/// injects (not a JS argument, so the JS arity is unchanged) to build the returned failure
/// or the thrown error.
// One export per (language, operation), each taking the same
// `(source, sourceType?, dialect?)` arguments (a tape export, also `into?`). The `$goalness`
// axis decides only whether a `sourceType` or `dialect` ARGUMENT is accepted, never the arity:
// there is no goalless twin of a goal-aware export to drift from it, and the `@fuzdev/tsv` loader
// (through the shared npm facade, `crates/tsv_wasm/npm/api.js`) calls every export the same way —
// the source, then the decoded source type and dialect, each a string or `undefined`.
//
// At Script goal `await` is an ordinary identifier — so a top-level `await` with an
// operand is a syntax error — and so are top-level `import`/`export` declarations,
// `import.meta` and a top-level `for await`. See `tsv parse --source-type` and
// `tsv_ts::__private::parse_as`.
//
// `tsv_ffi` spells the goal and the dialect as `u32` codes, and `tsv_wasm` takes
// the same optional strings this addon does; each binding's own
// `lang_bindings!` builds its bodies from the SAME `tsv_binding` macros, over one
// `goal_allowed!` tag, so which languages have a goal axis is one fact in one place
// rather than three that agree today.
macro_rules! lang_bindings {
    (
        $goalness:ident,
        $lang:ident,
        $engine:ident,
        $parse_internal_fn:ident, $parse_internal_js:literal,
        $parse_tape_fn:ident, $parse_tape_js:literal,
        $format_fn:ident, $format_js:literal
    ) => {
        /// The engine halves of this language's exports (see `lang_bindings!`).
        mod $engine {
            // the halves are each feature-gated; a strip-only build compiles none of them
            #[cfg(any(feature = "parse", feature = "format"))]
            use super::*;

            /// Parse only, no conversion.
            #[cfg(feature = "bench")]
            pub(super) fn parse_internal(
                source: &str,
                source_type: Option<String>,
                dialect: Option<String>,
            ) -> Result<(), Failure> {
                let reading = napi_reading(
                    source_type,
                    dialect,
                    goal_allowed!($goalness),
                    Family::Parse,
                )?;
                parse_internal!($goalness, $lang, source, reading, |e| {
                    Failure::parse(&e)
                })
            }

            /// The tape (`docs/tape_format.md`): the span-only wire as words — exactly the tape,
            /// padded to a whole word — lent to `take` while they sit in the thread's parked
            /// sink, so the export copies them to its host once, with no buffer between.
            #[cfg(feature = "parse")]
            pub(super) fn parse_tape_with<R>(
                source: &str,
                source_type: Option<String>,
                dialect: Option<String>,
                take: impl FnOnce(&[u32]) -> R,
            ) -> Result<R, Failure> {
                let reading = napi_reading(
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
                    |words: &[u32], _len: usize| take(words),
                    |e| Failure::parse(&e),
                    tape_failure
                )
            }

            /// [`parse_tape_with`]'s words as an owned buffer, for the tests.
            #[cfg(all(test, feature = "parse"))]
            pub(super) fn parse_tape(
                source: &str,
                source_type: Option<String>,
                dialect: Option<String>,
            ) -> Result<Vec<u32>, Failure> {
                parse_tape_with(source, source_type, dialect, <[u32]>::to_vec)
            }

            /// The formatted source.
            #[cfg(feature = "format")]
            pub(super) fn format(
                source: &str,
                source_type: Option<String>,
                dialect: Option<String>,
            ) -> Result<String, Failure> {
                let reading = napi_reading(
                    source_type,
                    dialect,
                    goal_allowed!($goalness),
                    Family::Format,
                )?;
                parse_format!($goalness, $lang, source, reading, |e| {
                    Failure::parse(&e)
                })
            }
        }

        /// Parse source to the internal AST only (no conversion, no
        /// serialization). Benchmark-only: `black_box` keeps the AST live so the
        /// parse can't be optimized away. `undefined`, or the returned `{ok: false, error}`.
        /// Compiled only under the `bench` feature, which no shipped build enables.
        #[cfg(feature = "bench")]
        #[napi(js_name = $parse_internal_js, catch_unwind)]
        pub fn $parse_internal_fn(
            env: &Env,
            source: String,
            source_type: Option<String>,
            dialect: Option<String>,
        ) -> napi::Result<Either<Undefined, Object<'_>>> {
            engine_export(env, || {
                $engine::parse_internal(&source, source_type, dialect)
            })
        }

        /// Parse source code and return its tape — the binary parse wire (`docs/tape_format.md`) —
        /// written into `into` when it holds the tape, as the count of words written, else as a
        /// `Uint32Array` over a fresh buffer the engine owns (a copy, which its garbage collector
        /// reclaims like any other, never an external buffer whose finalizer waits on the event
        /// loop); either way the tape's exact bytes are the header's length. Or the returned
        /// `{ok: false, error}` ([`failure_result`]). Engine plumbing: the npm loader's `parse_<lang>` decodes
        /// it, and no published entry exports it.
        #[cfg(feature = "parse")]
        #[napi(js_name = $parse_tape_js, catch_unwind)]
        pub fn $parse_tape_fn<'env>(
            env: &'env Env,
            source: String,
            source_type: Option<String>,
            dialect: Option<String>,
            into: Option<BufferSlice<'_>>,
        ) -> napi::Result<Either<Unknown<'env>, Object<'env>>> {
            engine_export(env, || {
                $engine::parse_tape_with(&source, source_type, dialect, |words| {
                    hand_over_tape(env, words, into)
                })?
                .map_err(|e| Failure::Plain(e.to_string()))
            })
        }

        /// Format source code and return the formatted string. The source type
        /// shapes only the parse the formatter runs; formatting is non-configurable.
        /// Omitted, it means none was named: the module grammar, retried as a script. The
        /// dialect says whether the source is read as JS or TypeScript, `ts` when omitted. A
        /// parse failure or a refusal is RETURNED, as `{ok: false, error}`.
        #[cfg(feature = "format")]
        #[napi(js_name = $format_js, catch_unwind)]
        pub fn $format_fn(
            env: &Env,
            source: String,
            source_type: Option<String>,
            dialect: Option<String>,
        ) -> napi::Result<Either<String, Object<'_>>> {
            engine_export(env, || $engine::format(&source, source_type, dialect))
        }
    };
}

lang_bindings!(
    nogoal,
    tsv_svelte,
    svelte_engine,
    parse_internal_svelte,
    "parse_internal_svelte",
    parse_tape_svelte,
    "parse_tape_svelte",
    format_svelte,
    "format_svelte"
);
lang_bindings!(
    goal,
    tsv_ts,
    typescript_engine,
    parse_internal_typescript,
    "parse_internal_typescript",
    parse_tape_typescript,
    "parse_tape_typescript",
    format_typescript,
    "format_typescript"
);
lang_bindings!(
    nogoal,
    tsv_css,
    css_engine,
    parse_internal_css,
    "parse_internal_css",
    parse_tape_css,
    "parse_tape_css",
    format_css,
    "format_css"
);

/// The engine half of `strip_typescript` (see `lang_bindings!` for the split): the JS, or
/// a parse failure as every parse export reports one, or a refusal with its construct
/// and span in the wire's coordinates.
#[cfg(feature = "strip")]
fn strip_typescript_engine(source: &str, source_type: Option<String>) -> Result<String, Failure> {
    let goal = napi_source_type(source_type, true, Family::Strip)?;
    tsv_ts::__private::with_stores(|stores| {
        match tsv_ts::__private::strip_into(source, goal, stores) {
            Ok(stripped) => Ok(stripped.code),
            Err(tsv_ts::StripError::Parse(e)) => Err(Failure::parse(&e)),
            // a refusal always reports; the `None` arm is unreachable, thrown with its message
            Err(tsv_ts::StripError::Refused {
                construct, error, ..
            }) => match error.to_report() {
                // the refusal's own report is `ErrorKind::Refusal`: `'refused'`
                Some(report) => Err(Failure::Returned {
                    kind: tsv_binding::failure_kind(report.kind),
                    construct: Some(construct.as_str()),
                    report,
                }),
                None => Err(Failure::Plain(format!("{error:#}"))),
            },
            // `StripError` is `#[non_exhaustive]`: a failure this binding does not know yet is
            // thrown with its message rather than given a `kind` the facade does not declare
            Err(other) => Err(Failure::Plain(format!("{other:#}"))),
        }
    })
}

/// Strip the types from TypeScript `source` (`tsv_ts::__private::strip_into`): the JS, every
/// type-only range blanked to whitespace so every surviving character keeps its line and UTF-16
/// column. The source type is read as `format_typescript` reads it: omitted, the module grammar
/// retried as a script; set, exact. A parse failure is returned as the parse exports return one;
/// a refusal is returned as `{ok: false, error}` with `kind` `'refused'`, its `construct` and
/// its span ([`failure_result`]).
#[cfg(feature = "strip")]
#[napi(js_name = "strip_typescript", catch_unwind)]
pub fn strip_typescript(
    env: &Env,
    source: String,
    source_type: Option<String>,
) -> napi::Result<Either<String, Object<'_>>> {
    engine_export(env, || strip_typescript_engine(&source, source_type))
}

/// The engine half of `parse_imports_typescript` (see `lang_bindings!` for the split): the
/// import records as the JSON `tsv_ts::__private::write_imports_json_string` writes, in
/// TypeScript's wire coordinates, or a parse failure as every parse export reports one.
#[cfg(feature = "imports")]
fn parse_imports_typescript_engine(
    source: &str,
    source_type: Option<String>,
    dialect: Option<String>,
) -> Result<String, Failure> {
    let reading = napi_reading(source_type, dialect, true, Family::Imports)?;
    parse_imports_json!(goal, tsv_ts, source, reading, |e| Failure::parse(&e))
}

/// The engine half of `parse_imports_svelte`: a component's import records, both scripts in
/// source order, as JSON in Svelte's wire coordinates (a leading BOM elided). Svelte has no
/// goal axis, so a source type or a dialect is refused.
#[cfg(feature = "imports")]
fn parse_imports_svelte_engine(
    source: &str,
    source_type: Option<String>,
    dialect: Option<String>,
) -> Result<String, Failure> {
    let reading = napi_reading(source_type, dialect, false, Family::Imports)?;
    parse_imports_json!(nogoal, tsv_svelte, source, reading, |e| {
        Failure::parse(&e)
    })
}

/// The import records of TypeScript `source` (`tsv_ts::parse_imports`), as a JSON string
/// for the host to `JSON.parse`: `{hasModuleSyntax, imports}`, every offset a UTF-16 code
/// unit. The source type is read as `strip_typescript` reads it: omitted, the module grammar
/// retried as a script; set, exact. The dialect is `format_typescript`'s. A parse failure is
/// returned as the parse exports return one ([`failure_result`]).
#[cfg(feature = "imports")]
#[napi(js_name = "parse_imports_typescript", catch_unwind)]
pub fn parse_imports_typescript(
    env: &Env,
    source: String,
    source_type: Option<String>,
    dialect: Option<String>,
) -> napi::Result<Either<String, Object<'_>>> {
    engine_export(env, || {
        parse_imports_typescript_engine(&source, source_type, dialect)
    })
}

/// The import records of a Svelte component (`tsv_svelte::parse_imports`), as
/// `parse_imports_typescript` returns them. A source type is refused (Svelte hard-wires
/// `Module`), and so is a dialect; a parse failure is returned as the parse exports return one.
#[cfg(feature = "imports")]
#[napi(js_name = "parse_imports_svelte", catch_unwind)]
pub fn parse_imports_svelte(
    env: &Env,
    source: String,
    source_type: Option<String>,
    dialect: Option<String>,
) -> napi::Result<Either<String, Object<'_>>> {
    engine_export(env, || {
        parse_imports_svelte_engine(&source, source_type, dialect)
    })
}

/// The release this addon was built from, its crate's `CARGO_PKG_VERSION` — the workspace
/// version every published package and crate carries. Engine plumbing, like
/// `parse_tape_<lang>`: no package entry exports it. The `@fuzdev/tsv` loader (`npm/addon.js`)
/// compares it with its own version once, at load, and refuses a pair from two releases — the
/// loader's tape decoder reads only its own release's tapes, and its facade states its own
/// release's behavior. In every build, whatever its features: the loader asks it before
/// anything else.
#[napi(js_name = "addon_version", catch_unwind)]
pub fn addon_version() -> napi::Result<&'static str> {
    catch_panic(|| Ok(env!("CARGO_PKG_VERSION")))
}

//
// Discovery: the gitignore-aware matcher + its `tsv_discover` verdicts
//
// A hand-mirrored twin of `tsv_wasm`'s `IgnoreStack` — same method names, same
// argument order, same return shapes — so `npm/cli.js`, which imports its
// engine from `./index.js`, drives either package's copy unchanged. The point
// is agreement by construction with the native CLI: one matcher and one prune
// decision behind every surface. Format-only, like the wasm side; discovery
// exists to feed the formatter.
//
// ⚠️ `Option<String>` is deliberately spelled `Either<String, Undefined>`.
// napi-rs maps `None` to JS `null`, wasm-bindgen maps it to `undefined`, and a
// package that swaps for the other must not change which of the two a caller
// sees. `Undefined` is napi-rs's `()`, so the none arm allocates nothing.

/// The hierarchical, git-faithful matcher for tsv's discovery ignore files, wrapping
/// `tsv_ignore::IgnoreStack`. Built up by the caller from a repo's `.gitignore` files plus
/// one override file per directory (`.formatignore`, or a `.prettierignore` where no sibling
/// `.formatignore` shadows it), pushed shallowest-first, then queried per path — for the
/// raw ignore status (`is_ignored`) and for the discovery verdicts and warning strings it
/// delegates to `tsv_discover` (`classify_dir`, `should_format_file`, `is_path_pruned`,
/// `excluded_argument_warning`, …). Exposed so every JS surface (`npm/cli.js`, the VS Code
/// extension) shares the exact same matcher **and** prune decision as the native CLI —
/// agreement by construction. Format-capable builds only: discovery exists to feed the
/// formatter.
///
/// The twin of `tsv_wasm`'s `IgnoreStack` — same method names, argument order and return
/// shapes — so `npm/cli.js`, which imports its engine from `./index.js`, drives either
/// package's copy unchanged.
#[cfg(feature = "format")]
#[napi]
pub struct IgnoreStack {
    inner: tsv_ignore::IgnoreStack,
}

#[cfg(feature = "format")]
#[napi]
impl IgnoreStack {
    /// An empty stack (ignores nothing until layers are added).
    #[napi(constructor, catch_unwind)]
    // `allow`, not `expect`: the lint fires without it, but through the `#[napi]` expansion
    // an expectation never registers as fulfilled.
    #[allow(clippy::new_without_default)] // napi exports the constructor
    pub fn new() -> napi::Result<IgnoreStack> {
        catch_panic(|| {
            Ok(IgnoreStack {
                inner: tsv_ignore::IgnoreStack::new(),
            })
        })
    }

    /// Push one directory's `.gitignore`. `anchor` is the directory relative to
    /// the format root, `/`-separated (`""` = the root). Push shallowest-first.
    #[napi(js_name = "push_gitignore", catch_unwind)]
    pub fn push_gitignore(&mut self, anchor: String, content: String) -> napi::Result<()> {
        catch_panic(|| {
            self.inner.push_gitignore(&anchor, &content);
            Ok(())
        })
    }

    /// Pop the most recently pushed `.gitignore` layer (a traversal unwinding
    /// out of a directory).
    #[napi(js_name = "pop_gitignore", catch_unwind)]
    pub fn pop_gitignore(&mut self) -> napi::Result<()> {
        catch_panic(|| {
            self.inner.pop_gitignore();
            Ok(())
        })
    }

    /// Push one directory's `.formatignore` as an override layer, applied after every
    /// `.gitignore`. `anchor` is the directory relative to the format root (`""` = root).
    #[napi(js_name = "push_formatignore", catch_unwind)]
    pub fn push_formatignore(&mut self, anchor: String, content: String) -> napi::Result<()> {
        catch_panic(|| {
            self.inner.push_formatignore(&anchor, &content);
            Ok(())
        })
    }

    /// Push one directory's `.prettierignore` as an override layer — the file read, inside a
    /// repo, in a directory with no `.formatignore`. Matched exactly as a `.formatignore`
    /// layer is; what differs is the file a warning about one of its rules names.
    #[napi(js_name = "push_prettierignore", catch_unwind)]
    pub fn push_prettierignore(&mut self, anchor: String, content: String) -> napi::Result<()> {
        catch_panic(|| {
            self.inner.push_prettierignore(&anchor, &content);
            Ok(())
        })
    }

    /// Pop the most recently pushed override layer (a traversal unwinding out of a
    /// directory).
    #[napi(js_name = "pop_override", catch_unwind)]
    pub fn pop_override(&mut self) -> napi::Result<()> {
        catch_panic(|| {
            self.inner.pop_override();
            Ok(())
        })
    }

    /// Whether `path` (relative to the format root, `/`-separated) is ignored;
    /// `is_dir` marks directories so trailing-`/` patterns apply — a symbolic link is
    /// not one, whatever it points at, as git reads one.
    #[napi(js_name = "is_ignored", catch_unwind)]
    pub fn is_ignored(&self, path: String, is_dir: bool) -> napi::Result<bool> {
        catch_panic(|| {
            Ok(self
                .inner
                .is_ignored(&path, tsv_ignore::PathKind::from_is_dir(is_dir)))
        })
    }

    /// The discovery verdict for one child **directory**, delegating to
    /// `tsv_discover::classify_dir` — the safety-net / build-output-heuristic / matcher
    /// decision shared with the native CLI — as its tag (`DirVerdict::as_tag`):
    /// `"descend"`, `"prune"`, or `"prune_warn"`. `child_rel` is the directory's
    /// format-root-relative `/`-separated path (its last segment the name), and
    /// `heuristic_active` is true while no `.gitignore` governs this level. On
    /// `"prune_warn"` the caller fetches the message via
    /// [`shadow_warning`](IgnoreStack::shadow_warning).
    ///
    /// A string tag rather than an enum or a returned struct: it allocates no JS object on
    /// the common descend path, and both packages' declarations name the three tags, so
    /// the two type-check interchangeably.
    #[napi(js_name = "classify_dir", catch_unwind)]
    pub fn classify_dir(&self, child_rel: String, heuristic_active: bool) -> napi::Result<String> {
        catch_panic(|| {
            Ok(tsv_discover::classify_dir(
                &child_rel,
                tsv_discover::BuildOutputHeuristic::from_active(heuristic_active),
                &self.inner,
            )
            .as_tag()
            .to_string())
        })
    }

    /// Whether a child **file** should be formatted (a formattable extension and
    /// not ignored). `child_rel` is the file's format-root-relative `/`-separated path
    /// (its last segment the name).
    #[napi(js_name = "should_format_file", catch_unwind)]
    pub fn should_format_file(&self, child_rel: String) -> napi::Result<bool> {
        catch_panic(|| Ok(tsv_discover::should_format_file(&child_rel, &self.inner)))
    }

    /// Whether `rel` (a format-root-relative file path) is skipped because some
    /// ancestor directory would be pruned by discovery — the safety nets, the
    /// build-output heuristic, or the matcher. A per-file companion to
    /// `classify_dir` for a consumer with no top-down traversal: it reconstructs
    /// each ancestor's `heuristic_active` from this stack's own pushed
    /// `.gitignore` anchors, so it takes no extra arguments. Pair with
    /// `is_ignored(rel, false)` for the file-level match.
    #[napi(js_name = "is_path_pruned", catch_unwind)]
    pub fn is_path_pruned(&self, rel: String) -> napi::Result<bool> {
        catch_panic(|| Ok(tsv_discover::is_path_pruned(&rel, &self.inner)))
    }

    /// The shadow warning a walk raises on the way down to `rel` (a format-root-relative
    /// file path): `shadow_warning`'s text for the first ancestor directory
    /// `is_path_pruned` stops at, when it was pruned — by the build-output heuristic or by
    /// an ignore rule — under an override-layer re-include; `undefined` otherwise. The per-file companion to
    /// `classify_dir`'s `"prune_warn"` for a consumer with no top-down traversal.
    /// `loose_root` is the format root's display path outside a git repo (`undefined`
    /// inside one).
    #[napi(js_name = "path_shadow_warning", catch_unwind)]
    pub fn path_shadow_warning(
        &self,
        rel: String,
        loose_root: Option<String>,
    ) -> napi::Result<Either<String, Undefined>> {
        catch_panic(|| {
            Ok(or_undefined(tsv_discover::path_shadow_warning(
                &rel,
                loose_root.as_deref(),
                &self.inner,
            )))
        })
    }

    /// The argument error for an explicitly named **file** whose extension tsv
    /// doesn't format; `undefined` when the extension is formattable. A method
    /// (not a free function) so it rides the class through the package facade;
    /// the receiver is unused — an argument check runs before any matcher
    /// exists. Single source of truth with the native CLI, including the
    /// rendered extension list, so `npm/cli.js` never hand-mirrors
    /// `FORMATTABLE_EXTENSIONS`.
    #[napi(js_name = "unsupported_extension_error", catch_unwind)]
    pub fn unsupported_extension_error(
        &self,
        path: String,
    ) -> napi::Result<Either<String, Undefined>> {
        catch_panic(|| {
            Ok(or_undefined(tsv_discover::unsupported_extension_error(
                &path,
            )))
        })
    }

    /// The shadow warning text for a pruned directory `dir` (format-root relative) — pruned
    /// by the build-output heuristic or by an ignore rule, which the text says;
    /// `undefined` when no override-layer re-include is written under `dir`. The text names the file holding that rule, which it reads from this stack.
    /// `loose_root` is the format root's display path outside a git repo (`undefined`
    /// inside one). Single source of truth with the native CLI — the JS CLI never
    /// templates this string.
    #[napi(js_name = "shadow_warning", catch_unwind)]
    pub fn shadow_warning(
        &self,
        dir: String,
        loose_root: Option<String>,
    ) -> napi::Result<Either<String, Undefined>> {
        catch_panic(|| {
            Ok(or_undefined(tsv_discover::shadow_warning(
                &dir,
                loose_root.as_deref(),
                &self.inner,
            )))
        })
    }

    /// The `.prettierignore`-outside-a-repo warning for the target root `dir`
    /// (its display path); `undefined` unless, outside a git repo, a
    /// target-root `.prettierignore` is present and unshadowed by a sibling
    /// `.formatignore`. The JS CLI calls this once at the target root and pushes
    /// any returned string into its warnings channel — single source of truth
    /// with the native CLI, never templated in JS.
    #[napi(js_name = "prettierignore_outside_repo_warning", catch_unwind)]
    pub fn prettierignore_outside_repo_warning(
        &self,
        dir: String,
        in_repo: bool,
        has_prettierignore: bool,
        has_formatignore: bool,
    ) -> napi::Result<Either<String, Undefined>> {
        catch_panic(|| {
            Ok(or_undefined(
                tsv_discover::prettierignore_outside_repo_warning(
                    &dir,
                    tsv_discover::DirIgnoreFiles {
                        in_repo,
                        formatignore: has_formatignore,
                        prettierignore: has_prettierignore,
                    },
                ),
            ))
        })
    }

    /// The heads-up when, inside a git repo, a directory holds both a
    /// `.formatignore` and a `.prettierignore` — the sibling `.formatignore`
    /// shadows the `.prettierignore`, so its rules go unread there.
    /// `undefined` unless both files are present inside a repo.
    #[napi(js_name = "prettierignore_shadowed_warning", catch_unwind)]
    pub fn prettierignore_shadowed_warning(
        &self,
        dir: String,
        in_repo: bool,
        has_prettierignore: bool,
        has_formatignore: bool,
    ) -> napi::Result<Either<String, Undefined>> {
        catch_panic(|| {
            Ok(or_undefined(tsv_discover::prettierignore_shadowed_warning(
                &dir,
                tsv_discover::DirIgnoreFiles {
                    in_repo,
                    formatignore: has_formatignore,
                    prettierignore: has_prettierignore,
                },
            )))
        })
    }

    /// The warning for an in-tree `.gitignore` that is a symbolic link — which git does
    /// not follow, so its rules are not applied. `path` is the link's path. Single source
    /// of truth with the native CLI — the JS CLI never templates this string.
    #[napi(js_name = "gitignore_symlink_warning", catch_unwind)]
    pub fn gitignore_symlink_warning(&self, path: String) -> napi::Result<String> {
        catch_panic(|| Ok(tsv_discover::gitignore_symlink_warning(&path)))
    }

    /// The warning for a path an argument named — a file, or a directory root — that an
    /// ignore file puts out of scope; `undefined` when no rule excludes it, and for a named
    /// file a `.formatignore` or `.prettierignore` excludes, which is skipped quietly.
    /// Whether the path is in scope is `is_ignored(rel, is_dir)`. `display` is the argument
    /// as given, `rel` its format-root-relative path, `loose_root` the format root's display
    /// path outside a git repo (`undefined` inside one). Single source of truth with the
    /// native CLI — the JS CLI never templates this string.
    #[napi(js_name = "excluded_argument_warning", catch_unwind)]
    pub fn excluded_argument_warning(
        &self,
        display: String,
        rel: String,
        is_dir: bool,
        loose_root: Option<String>,
    ) -> napi::Result<Either<String, Undefined>> {
        catch_panic(|| {
            Ok(or_undefined(tsv_discover::excluded_argument_warning(
                &display,
                &rel,
                tsv_ignore::PathKind::from_is_dir(is_dir),
                loose_root.as_deref(),
                &self.inner,
            )))
        })
    }

    /// The traversal error for a relative path argument, a directory root or a file, that the
    /// working directory cannot resolve (it was deleted). The receiver is unused — the refusal
    /// comes before any matcher is assembled. Single source of truth with the native CLI.
    #[napi(js_name = "unresolvable_root_error", catch_unwind)]
    pub fn unresolvable_root_error(&self, root: String) -> napi::Result<String> {
        catch_panic(|| Ok(tsv_discover::unresolvable_root_error(&root)))
    }
}

/// `Option<String>` as JS `string | undefined` rather than napi-rs's default
/// `string | null` — the wasm package's shape, which this one must match.
#[cfg(feature = "format")]
fn or_undefined(value: Option<String>) -> Either<String, Undefined> {
    match value {
        Some(s) => Either::A(s),
        None => Either::B(()),
    }
}

/// Deliberately panic inside the binding — the panic-contract probe.
///
/// Compiled only under the test-only `panic_probe` feature (`npm run
/// test:napi` builds with it; published artifacts never carry it).
/// `scripts/test_napi.ts` drives it to prove the contract end to end: the panic
/// unwinds into [`catch_panic`], surfaces as a thrown JS error whose message is exactly
/// `panic: tsv_napi panic probe`, and the process plus the per-thread state stay usable
/// afterwards. It panics *inside* the language stores' slot (`with_stores`), and inside
/// the doc arena's under `format`, so the take/park recovery is exercised with that state
/// genuinely in flight.
#[cfg(feature = "panic_probe")]
#[napi(js_name = "__panic_probe", catch_unwind)]
// `allow`, not `expect`: same `#[napi]`-expansion artifact as `IgnoreStack::new` above.
#[allow(clippy::panic)] // panicking is the export's entire purpose
pub fn panic_probe() -> napi::Result<()> {
    catch_panic(|| {
        tsv_ts::__private::with_stores(|_stores| -> napi::Result<()> {
            #[cfg(feature = "format")]
            {
                tsv_lang::doc::arena::with_doc_arena(|_arena| panic!("tsv_napi panic probe"))
            }
            #[cfg(not(feature = "format"))]
            {
                panic!("tsv_napi panic probe")
            }
        })
    })
}

/// The probe's twin with a payload that is no string (`std::panic::panic_any` with an
/// integer), which `tsv_binding::format_panic` renders `panic: <unknown>`, as the C FFI does.
#[cfg(feature = "panic_probe")]
#[napi(js_name = "__panic_probe_any", catch_unwind)]
// `allow`, not `expect`: same `#[napi]`-expansion artifact as `IgnoreStack::new` above.
#[allow(clippy::panic)] // panicking is the export's entire purpose
pub fn panic_probe_any() -> napi::Result<()> {
    catch_panic(|| std::panic::panic_any(7_i32))
}

// Drive every entry point in-process so `cargo test` exercises the native
// binding without a Node host (the Deno/WASM smoke paths don't cover napi).
// These call the plain Rust functions the `#[napi]` macro wraps; the JS
// marshalling layer is what `scripts/test_napi.ts` covers under Node.
#[cfg(test)]
mod tests {
    use super::*;

    /// Signature shared by every `format` engine half and the JSON wire references below.
    #[cfg(any(feature = "format", feature = "parse"))]
    type StringFn = fn(&str, Option<String>, Option<String>) -> Result<String, Failure>;

    /// The span-only JSON wire of a parse, read at the source type as a parse export reads
    /// one — the product of the C FFI's and the CLI's parse, which no export of this addon
    /// emits — the reference a parse failure and a source-type refusal of every export here is
    /// graded against. The `parse` feature's alone: it brings every language's `json` layer.
    macro_rules! json_wire {
        ($name:ident, $goalness:ident, $lang:ident) => {
            #[cfg(feature = "parse")]
            fn $name(
                source: &str,
                source_type: Option<String>,
                dialect: Option<String>,
            ) -> Result<String, Failure> {
                let reading = napi_reading(
                    source_type,
                    dialect,
                    goal_allowed!($goalness),
                    Family::Parse,
                )?;
                tsv_binding::parse_convert!(
                    $goalness,
                    $lang,
                    convert_ast_json_string,
                    source,
                    reading,
                    |e| Failure::parse(&e)
                )
            }
        };
    }
    json_wire!(typescript_json, goal, tsv_ts);
    json_wire!(css_json, nogoal, tsv_css);
    json_wire!(svelte_json, nogoal, tsv_svelte);
    /// Signature shared by every `parse_internal` engine half.
    #[cfg(feature = "bench")]
    type UnitFn = fn(&str, Option<String>, Option<String>) -> Result<(), Failure>;

    /// Call at the default (Module) goal, i.e. with the `source_type` argument omitted —
    /// the shape every non-TypeScript caller uses.
    #[cfg(any(feature = "format", feature = "parse"))]
    fn at_default(f: StringFn, source: &str) -> Result<String, Failure> {
        f(source, None, None)
    }

    /// Call at an explicit goal.
    #[cfg(feature = "parse")]
    fn at_goal(f: StringFn, source: &str, goal: &str) -> Result<String, Failure> {
        f(source, Some(goal.to_owned()), None)
    }

    // --- format: normalizes, every language (exact output) ---

    #[test]
    #[cfg(feature = "format")]
    fn format_normalizes_per_language() {
        let cases: [(&str, StringFn, &str, &str); 3] = [
            (
                "typescript",
                typescript_engine::format,
                "const   x=1",
                "const x = 1;\n",
            ),
            (
                "css",
                css_engine::format,
                "a{color:red}",
                "a {\n\tcolor: red;\n}\n",
            ),
            (
                "svelte",
                svelte_engine::format,
                "<div   >x</div   >",
                "<div>x</div>\n",
            ),
        ];
        for (label, f, input, expected) in cases {
            assert_eq!(at_default(f, input).unwrap(), expected, "{label} format");
        }
    }

    // --- the goal axis: script accepts `await` as identifier, module rejects ---

    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn typescript_goal_switches_await() {
        use typescript_engine::{format, parse_tape};
        // `await` is an ordinary identifier at Script goal, reserved at Module goal.
        let src = "var await = 1;\n";
        assert!(parse_tape(src, Some("script".to_owned()), None).is_ok());
        assert!(parse_tape(src, Some("module".to_owned()), None).is_err());
        // An omitted goal is the Module default, not a third behavior.
        assert!(parse_tape(src, None, None).is_err());
        #[cfg(feature = "bench")]
        {
            use typescript_engine::parse_internal;
            assert!(parse_internal(src, Some("script".to_owned()), None).is_ok());
            assert!(parse_internal(src, Some("module".to_owned()), None).is_err());
            assert!(parse_internal(src, None, None).is_err());
        }
        // The format twin: the goal shapes the parse the formatter runs.
        assert_eq!(
            at_goal(format, "var   await=1", "script").unwrap(),
            "var await = 1;\n",
            "script-goal format"
        );
        assert!(at_goal(format, src, "module").is_err());
        // An invalid `sourceType` string is a thrown error, not a silent module fallback.
        assert!(parse_tape(src, Some("sloppy".to_owned()), None).is_err());
        assert!(at_goal(format, src, "sloppy").is_err());
    }

    // --- the dialect axis: two comparisons in JS, one generic call in TypeScript ---

    #[test]
    #[cfg(all(feature = "format", feature = "parse", feature = "imports"))]
    fn typescript_dialect_switches_the_reading() {
        use typescript_engine::{format, parse_tape};
        let js = || Some("js".to_owned());
        let ts = || Some("ts".to_owned());
        let src = "f(a < (x | y), c > (d));\n";
        assert_eq!(
            format(src, None, js()).as_deref(),
            Ok("f(a < (x | y), c > d);\n")
        );
        assert_eq!(
            format(src, None, ts()).as_deref(),
            Ok("f(a<x | y, c>(d));\n")
        );
        assert_eq!(format(src, None, None), format(src, None, ts()));
        assert_eq!(parse_tape(src, None, None), parse_tape(src, None, ts()));
        assert_ne!(parse_tape(src, None, js()), parse_tape(src, None, ts()));
        assert_ne!(
            typescript_json(src, None, js()),
            typescript_json(src, None, ts())
        );
        // JS alone reads this one
        let src = "f(a < b, c >\n d);\n";
        assert!(parse_tape(src, None, js()).is_ok());
        assert!(parse_tape(src, None, None).is_err());
        assert!(parse_imports_typescript_engine(src, None, js()).is_ok());
        assert!(parse_imports_typescript_engine(src, None, None).is_err());
        #[cfg(feature = "bench")]
        {
            use typescript_engine::parse_internal;
            assert!(parse_internal(src, None, js()).is_ok());
            assert!(parse_internal(src, None, None).is_err());
        }
        // a name that is neither, and any name on a language with no such axis
        let invalid = || Failure::Plain("invalid dialect 'JS' (expected 'js' or 'ts')".to_owned());
        let named = || Some("JS".to_owned());
        assert_eq!(format(src, None, named()), Err(invalid()));
        assert_eq!(parse_tape(src, None, named()), Err(invalid()));
        assert_eq!(
            parse_imports_typescript_engine(src, None, named()),
            Err(invalid())
        );
        let refused = |noun: &str| {
            Failure::Plain(format!(
                "{noun} option 'dialect' is only supported for TypeScript"
            ))
        };
        assert_eq!(
            svelte_engine::format("", None, ts()),
            Err(refused("format"))
        );
        assert_eq!(css_engine::format("", None, js()), Err(refused("format")));
        assert_eq!(
            svelte_engine::parse_tape("", None, js()),
            Err(refused("parse"))
        );
        assert_eq!(
            css_engine::parse_tape("", None, ts()),
            Err(refused("parse"))
        );
        assert_eq!(
            parse_imports_svelte_engine("", None, js()),
            Err(refused("imports"))
        );
    }

    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn goalless_languages_reject_a_goal_argument() {
        // Svelte hard-wires Module and CSS has no goal, so a `sourceType` argument asks
        // for something that cannot be honored — the caller is told rather than
        // silently served a Module parse. The same stance `tsv_wasm`'s flat
        // exports and the npm facade's options reader take.
        //
        // Every export, not one per language: each is a separately generated entry point
        // that calls `napi_source_type` on its own line, so a refusal can be lost on exactly
        // one of them. `parse_tape_*` and `parse_internal_*` return no string and are driven
        // separately below.
        let cases: [(&str, StringFn, &str); 2] = [
            ("svelte format", svelte_engine::format, "<div>x</div>"),
            ("css format", css_engine::format, "a { color: red }"),
        ];
        for (label, f, src) in cases {
            // Even `"module"` — the value they would have used — is refused: the
            // rejection is of the AXIS, so a caller cannot read agreement into it.
            // The whole sentence is asserted, noun included: this addon is
            // published on its own, and the loader and `tsv_wasm` spell it with the
            // export family up front. A refusal is a plain error, never a pointed one.
            let noun = if label.contains("format") {
                "format"
            } else {
                "parse"
            };
            for goal in ["script", "module"] {
                assert_eq!(
                    at_goal(f, src, goal),
                    Err(Failure::Plain(format!(
                        "{noun} option 'sourceType' is only supported for TypeScript"
                    ))),
                    "{label} at {goal}"
                );
            }
            at_default(f, src).unwrap_or_else(|e| panic!("{label}: {}", e.message()));
        }

        let tapes: [(&str, TapeFn, &str); 2] = [
            (
                "svelte parse_tape",
                svelte_engine::parse_tape,
                "<div>x</div>",
            ),
            ("css parse_tape", css_engine::parse_tape, "a { color: red }"),
        ];
        for (label, f, src) in tapes {
            for goal in ["script", "module"] {
                assert_eq!(
                    f(src, Some(goal.to_owned()), None),
                    Err(Failure::Plain(
                        "parse option 'sourceType' is only supported for TypeScript".to_owned()
                    )),
                    "{label} at {goal}"
                );
            }
            f(src, None, None).unwrap_or_else(|e| panic!("{label}: {}", e.message()));
        }

        #[cfg(feature = "bench")]
        let internal: [(&str, UnitFn, &str); 2] = [
            (
                "svelte parse_internal",
                svelte_engine::parse_internal,
                "<div>x</div>",
            ),
            (
                "css parse_internal",
                css_engine::parse_internal,
                "a { color: red }",
            ),
        ];
        #[cfg(feature = "bench")]
        for (label, f, src) in internal {
            for goal in ["script", "module"] {
                assert_eq!(
                    f(src, Some(goal.to_owned()), None),
                    Err(Failure::Plain(
                        "parse option 'sourceType' is only supported for TypeScript".to_owned()
                    )),
                    "{label} at {goal}"
                );
            }
            f(src, None, None).unwrap_or_else(|e| panic!("{label}: {}", e.message()));
        }
    }

    // --- parse_internal: parses without converting (Ok, no JSON), every language ---

    #[test]
    #[cfg(feature = "bench")]
    fn parse_internal_ok_per_language() {
        let cases: [(&str, UnitFn, &str); 3] = [
            (
                "typescript",
                typescript_engine::parse_internal,
                "const x = 1;",
            ),
            ("css", css_engine::parse_internal, "a { color: red }"),
            ("svelte", svelte_engine::parse_internal, "<div>x</div>"),
        ];
        for (label, f, src) in cases {
            f(src, None, None).unwrap_or_else(|e| panic!("{label}: {}", e.message()));
        }
    }

    // --- errors: a parse failure carries its message and its point ---

    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn invalid_syntax_errors_per_language() {
        // Parse and format both fail a source that does not parse with a returned
        // `Failure` (`{ok: false, error}` across the boundary), its message and frame the
        // engine's, and the point the frame's header prints.
        type Engine = (&'static str, TapeFn, StringFn);
        let cases: [(Engine, &str); 3] = [
            (
                (
                    "typescript",
                    typescript_engine::parse_tape,
                    typescript_engine::format,
                ),
                "const = ;",
            ),
            (("css", css_engine::parse_tape, css_engine::format), "a {"),
            (
                ("svelte", svelte_engine::parse_tape, svelte_engine::format),
                "<div {",
            ),
        ];
        for ((label, parse_fn, format_fn), src) in cases {
            let parse_err = parse_fn(src, None, None).unwrap_err();
            let Failure::Returned {
                kind: "parse",
                construct: None,
                report,
            } = &parse_err
            else {
                panic!("{label} parse: a parse failure is returned, kind 'parse': {parse_err:?}");
            };
            assert!(
                report.frame.starts_with(&format!(
                    "{}:{} ",
                    report.start.line,
                    report.start.column + 1
                )),
                "{label} parse: the frame's header prints the point: {report:?}"
            );
            assert!(!report.message.contains('\n'), "{label}: {report:?}");
            assert_eq!(
                report.end, report.start,
                "{label}: a syntax error is a point"
            );
            assert_eq!(
                at_default(format_fn, src).unwrap_err(),
                parse_err,
                "{label} format: the same failure as the parse"
            );
            #[cfg(feature = "bench")]
            {
                let internal_fn: UnitFn = match label {
                    "typescript" => typescript_engine::parse_internal,
                    "css" => css_engine::parse_internal,
                    _ => svelte_engine::parse_internal,
                };
                assert_eq!(
                    internal_fn(src, None, None).unwrap_err(),
                    parse_err,
                    "{label} parse_internal: the same failure as the parse"
                );
            }
        }
    }

    /// A source past the depth limits fails every family with a returned `'too_deep'`, its own
    /// kind apart from a syntax error's: the parse, the format, the strip and the import records.
    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn depth_refusals_are_too_deep_in_every_family() {
        let nested = |open: &str, close: &str| format!("{}{}", open.repeat(300), close.repeat(300));
        let typescript = format!("x = {};", nested("[", "]"));
        let svelte = format!("<p>{{{}}}</p>", nested("[", "]"));
        let css = nested("a{", "}");
        type Engine = (&'static str, TapeFn, StringFn);
        let cases: [(Engine, &str); 3] = [
            (
                (
                    "typescript",
                    typescript_engine::parse_tape,
                    typescript_engine::format,
                ),
                &typescript,
            ),
            (("css", css_engine::parse_tape, css_engine::format), &css),
            (
                ("svelte", svelte_engine::parse_tape, svelte_engine::format),
                &svelte,
            ),
        ];
        let assert_too_deep = |label: &str, failure: Failure| {
            let Failure::Returned {
                kind: "too_deep",
                construct: None,
                report,
            } = &failure
            else {
                panic!("{label}: a depth refusal is returned, kind 'too_deep': {failure:?}");
            };
            assert!(
                report.message.contains("depth limit"),
                "{label}: {report:?}"
            );
            assert_eq!(report.end, report.start, "{label}: a point");
        };
        for ((label, parse_fn, format_fn), src) in cases {
            assert_too_deep(label, parse_fn(src, None, None).unwrap_err());
            assert_too_deep(label, at_default(format_fn, src).unwrap_err());
        }
        #[cfg(feature = "strip")]
        assert_too_deep(
            "strip",
            strip_typescript_engine(&typescript, None).unwrap_err(),
        );
        #[cfg(feature = "imports")]
        {
            assert_too_deep(
                "imports typescript",
                parse_imports_typescript_engine(&typescript, None, None).unwrap_err(),
            );
            assert_too_deep(
                "imports svelte",
                parse_imports_svelte_engine(&svelte, None, None).unwrap_err(),
            );
        }
    }

    // --- parse_tape: the language writer's tape, and its failures exactly ---

    /// Signature shared by every `parse_tape` engine half.
    #[cfg(feature = "parse")]
    type TapeFn = fn(&str, Option<String>, Option<String>) -> Result<Vec<u32>, Failure>;

    /// The tape the language's own wire writer writes for `source` into a sink of its own, on
    /// stores of its own — what the export must hand back word for word.
    #[cfg(feature = "parse")]
    fn writer_tape(label: &str, source: &str) -> Result<Vec<u32>, Failure> {
        let mut sink = tsv_binding::tape::TapeSink::new();
        match label {
            "typescript" => {
                let ast = tsv_ts::__private::parse(source).map_err(|e| Failure::parse(&e))?;
                tsv_ts::__private::write_tape(&ast, source, &mut sink);
            }
            "css" => {
                let ast = tsv_css::__private::parse(source).map_err(|e| Failure::parse(&e))?;
                tsv_css::__private::write_tape(&ast, source, &mut sink);
            }
            _ => {
                let ast = tsv_svelte::__private::parse(source).map_err(|e| Failure::parse(&e))?;
                tsv_svelte::__private::write_tape(&ast, source, &mut sink);
            }
        }
        Ok(sink.finish_words().unwrap().0.to_vec())
    }

    /// The tape export is its language's own wire writer's tape — which also guards the
    /// `lang_bindings!` wiring, since a transposed invocation writes another language's tape —
    /// a whole number of words over the tape's exact bytes, and every failure is the parse's
    /// own: a parse failure, a refused source type, as the JSON wire's parse reports them. The
    /// tape itself is graded against the transcoder by the tape gates.
    #[test]
    #[cfg(feature = "parse")]
    fn parse_tape_is_the_writers_tape_and_its_failures() {
        let cases: [(&str, StringFn, TapeFn, &str, &str); 3] = [
            (
                "typescript",
                typescript_json,
                typescript_engine::parse_tape,
                "\u{FEFF}const é = 'x😀';",
                "const = ;",
            ),
            (
                "css",
                css_json,
                css_engine::parse_tape,
                "\u{FEFF}a::before { content: 'é' }",
                "a {",
            ),
            (
                "svelte",
                svelte_json,
                svelte_engine::parse_tape,
                "\u{FEFF}<div title=\"é\">x😀</div>",
                "<div {",
            ),
        ];
        for (label, json_fn, tape_fn, good, bad) in cases {
            let words =
                tape_fn(good, None, None).unwrap_or_else(|e| panic!("{label}: {}", e.message()));
            assert_eq!(
                Ok(words.clone()),
                writer_tape(label, good),
                "{label}: the writer's tape"
            );
            let len = 32 + words[3] as usize * 4 + words[4] as usize;
            assert_eq!(
                words.len(),
                len.div_ceil(4),
                "{label}: padded to a whole word"
            );
            assert_eq!(
                tape_fn(bad, None, None).unwrap_err(),
                at_default(json_fn, bad).unwrap_err(),
                "{label}: the parse failure is the parse's"
            );
            if label != "typescript" {
                assert_eq!(
                    tape_fn(good, Some("module".to_owned()), None).unwrap_err(),
                    at_goal(json_fn, good, "module").unwrap_err(),
                    "{label}: the source-type refusal is the parse's"
                );
            }
        }
        // the goal axis reads as the JSON wire's parse reads it
        let src = "var await = 1;\n";
        assert!(typescript_engine::parse_tape(src, Some("script".to_owned()), None).is_ok());
        assert_eq!(
            typescript_engine::parse_tape(src, None, None).unwrap_err(),
            at_default(typescript_json, src).unwrap_err()
        );
        assert_eq!(
            typescript_engine::parse_tape(src, Some("sloppy".to_owned()), None).unwrap_err(),
            at_goal(typescript_json, src, "sloppy").unwrap_err()
        );
    }

    /// A point as `(offset, line, column)` — `WirePoint` is `#[non_exhaustive]`, so a test
    /// outside `tsv_lang` compares its fields rather than building one.
    #[cfg(all(feature = "parse", any(feature = "format", feature = "strip")))]
    fn point(point: WirePoint) -> (u32, u32, u32) {
        (point.offset, point.line, point.column)
    }

    /// The start of a returned failure's span, for the tests that read only the point.
    #[cfg(all(feature = "format", feature = "parse"))]
    fn failure_start(failure: &Failure) -> Option<(u32, u32, u32)> {
        match failure {
            Failure::Returned { report, .. } => Some(point(report.start)),
            Failure::Plain(_) => None,
        }
    }

    /// The format path's failure is reported in the caller's coordinates, not the
    /// CR-folded text's the formatter parses: the same point the parse of the same source
    /// reports, past a CRLF and an astral character.
    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn format_failure_point_is_the_sources() {
        let src = "const a = '\u{1D49C}';\r\nconst = ;\r\n";
        let parse_err = at_default(typescript_json, src).unwrap_err();
        assert_eq!(failure_start(&parse_err), Some((23, 2, 6)), "{parse_err:?}");
        assert_eq!(
            at_default(typescript_engine::format, src).unwrap_err(),
            parse_err
        );
    }

    /// A format's refusal of a source that parses (a lone CR inside a Svelte in-tag `//`
    /// comment) is returned as a refusal, never as a parse failure — the parse of the same
    /// bytes succeeds — over a span covering the CR.
    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn format_refusal_carries_its_span() {
        let src = "<p>a</p>\n<div // c\rclass=\"x\"\n>hi</div>\n";
        assert!(at_default(svelte_json, src).is_ok());
        let refused = at_default(svelte_engine::format, src).unwrap_err();
        let Failure::Returned {
            kind: "refused",
            construct: None,
            report,
        } = &refused
        else {
            panic!("expected a refusal: {refused:?}");
        };
        assert!(
            report.message.starts_with("Lone carriage return"),
            "{report:?}"
        );
        assert!(!report.message.contains('\n'), "{report:?}");
        assert!(report.frame.starts_with("2:10 <div // c\n"), "{report:?}");
        assert_eq!(
            (point(report.start), point(report.end)),
            ((18, 2, 9), (19, 2, 10))
        );
    }

    // --- the type strip: the code, a parse failure, a refusal with its span ---

    #[test]
    #[cfg(all(feature = "strip", feature = "parse"))]
    fn strip_typescript_engine_outcomes() {
        assert_eq!(
            strip_typescript_engine("let x: T = 1;\n", None),
            Ok("let x    = 1;\n".to_string())
        );
        // a parse failure is the one the parse export reports for the same source
        let src = "let = ;\n";
        assert_eq!(
            strip_typescript_engine(src, None).unwrap_err(),
            at_default(typescript_json, src).unwrap_err()
        );
        // a refusal carries the construct and both points, in UTF-16 units (the astral
        // character ahead of the enum is two)
        let src = "let \u{1D49C}: T = 1;\nenum E {}\n";
        let Failure::Returned {
            kind: "refused",
            construct: Some(construct),
            report,
        } = strip_typescript_engine(src, None).unwrap_err()
        else {
            panic!("expected a refusal");
        };
        assert_eq!(construct, "enum");
        assert_eq!(
            (point(report.start), point(report.end)),
            ((15, 2, 0), (24, 2, 9))
        );
        assert_eq!(report.message, "cannot strip an enum");
        assert_eq!(report.frame, "2:1 enum E {}\n    ^ here");
    }

    #[test]
    #[cfg(all(feature = "imports", feature = "parse"))]
    fn parse_imports_engines_outcomes() {
        assert_eq!(
            parse_imports_typescript_engine("import a from 'a';\n", None, None),
            Ok(concat!(
                r#"{"hasModuleSyntax":true,"imports":[{"kind":"static","start":0,"end":18,"#,
                r#""specifier":{"value":"a","start":15,"end":16},"typeOnly":null,"#,
                r#""phase":null,"attributes":null}]}"#
            )
            .to_string())
        );
        // unset: the module grammar, retried as a script
        assert_eq!(
            parse_imports_typescript_engine("with (o) {}\n", None, None),
            Ok(r#"{"hasModuleSyntax":false,"imports":[]}"#.to_string())
        );
        // a named goal is exact
        let src = "import a from 'a';\n";
        assert_eq!(
            parse_imports_typescript_engine(src, Some("script".into()), None).unwrap_err(),
            typescript_json(src, Some("script".into()), None).unwrap_err()
        );
        // a parse failure is the one the parse export reports for the same source
        let src = "let = ;\n";
        assert_eq!(
            parse_imports_typescript_engine(src, None, None).unwrap_err(),
            at_default(typescript_json, src).unwrap_err()
        );
        // Svelte: document offsets, UTF-16 units (the astral character is two)
        assert_eq!(
            parse_imports_svelte_engine("<p>\u{1D49C}</p><script>import 'b';</script>", None, None),
            Ok(concat!(
                r#"{"hasModuleSyntax":true,"imports":[{"kind":"static","start":17,"end":28,"#,
                r#""specifier":{"value":"b","start":25,"end":26},"typeOnly":null,"#,
                r#""phase":null,"attributes":null}]}"#
            )
            .to_string())
        );
        // a leading BOM: TypeScript counts it, as acorn does; Svelte elides it, as its parse does
        assert_eq!(
            parse_imports_typescript_engine("\u{FEFF}import a from 'x';\n", None, None),
            Ok(concat!(
                r#"{"hasModuleSyntax":true,"imports":[{"kind":"static","start":1,"end":19,"#,
                r#""specifier":{"value":"x","start":16,"end":17},"typeOnly":null,"#,
                r#""phase":null,"attributes":null}]}"#
            )
            .to_string())
        );
        assert_eq!(
            parse_imports_svelte_engine("\u{FEFF}<script>import 'x';</script>", None, None),
            Ok(concat!(
                r#"{"hasModuleSyntax":true,"imports":[{"kind":"static","start":8,"end":19,"#,
                r#""specifier":{"value":"x","start":16,"end":17},"typeOnly":null,"#,
                r#""phase":null,"attributes":null}]}"#
            )
            .to_string())
        );
        let src = "<div";
        assert_eq!(
            parse_imports_svelte_engine(src, None, None).unwrap_err(),
            at_default(svelte_json, src).unwrap_err()
        );
        // Svelte has no goal axis
        assert_eq!(
            parse_imports_svelte_engine("", Some("module".into()), None),
            Err(Failure::Plain(
                "imports option 'sourceType' is only supported for TypeScript".to_string()
            ))
        );
        assert_eq!(
            parse_imports_typescript_engine("", Some("sloppy".into()), None),
            Err(Failure::Plain(
                "invalid sourceType 'sloppy' (expected 'script' or 'module')".to_string()
            ))
        );
    }

    #[test]
    #[cfg(all(feature = "strip", feature = "parse"))]
    fn strip_typescript_engine_reads_the_source_type_as_format_does() {
        let sloppy = "with (o as any) {}\n";
        // unset: the module grammar, retried as a script
        assert_eq!(
            strip_typescript_engine(sloppy, None),
            Ok("with (o       ) {}\n".to_string())
        );
        assert_eq!(
            strip_typescript_engine(sloppy, Some("script".into())),
            Ok("with (o       ) {}\n".to_string())
        );
        // a named goal is exact: no retry
        assert_eq!(
            strip_typescript_engine(sloppy, Some("module".into())).unwrap_err(),
            typescript_json(sloppy, Some("module".into()), None).unwrap_err()
        );
        assert_eq!(
            strip_typescript_engine(sloppy, Some("sloppy".into())),
            Err(Failure::Plain(
                "invalid sourceType 'sloppy' (expected 'script' or 'module')".to_string()
            ))
        );
    }

    // --- the per-thread arenas are reset+reused across calls (warm-path soundness) ---

    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn repeated_calls_reuse_arenas() {
        // This crate's distinctive risk: `with_doc_arena` and the language
        // crates' parked stores keep one set per thread and reset it at the
        // start of each call, so nothing built in a prior call may leak past
        // the next reset. Two back-to-back formats on a warm arena must produce
        // identical output, and interleaving a parse (which drives the stores
        // on its own) between them must not perturb the format result.
        let format = typescript_engine::format;
        let once = at_default(format, "const   x=1").unwrap();
        let twice = at_default(format, "const   x=1").unwrap();
        assert_eq!(once, twice, "second format on a warm arena diverged");
        typescript_engine::parse_tape("const y = 2;", None, None).unwrap();
        let after_parse = at_default(format, "const   x=1").unwrap();
        assert_eq!(once, after_parse, "interleaved parse perturbed format");
    }

    // --- the per-thread stores are taken and parked across calls (warm-path soundness) ---

    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn warm_stores_answer_as_the_one_shot_functions_do() {
        // Every engine half parses into stores `tsv_binding`'s macros take out of the
        // thread's slots and park rewound: TypeScript's, CSS's, and for a Svelte document
        // one of each. A run of documents through the assembled exports, the three
        // languages interleaved on one thread and a failed parse among them, must answer
        // each call as the public free function does — which takes the same slots (the
        // stores, and the doc arena on a format) and parks them back capped, so the two
        // protocols hand the slots to each other call by call. Both are graded against the
        // free function run on a thread of its own, whose slots start empty, so the oracle
        // answers from fresh stores whatever the slots this thread shares hold.
        type OneShot = fn(&str) -> tsv_ts::Result<String>;
        fn on_fresh_thread(f: OneShot, source: &str) -> Result<String, Failure> {
            let source = source.to_owned();
            std::thread::spawn(move || f(&source).map_err(|e| Failure::parse(&e)))
                .join()
                .expect("the oracle thread panicked")
        }
        struct Engine<'a> {
            label: &'a str,
            sources: &'a [&'a str],
            format: StringFn,
            free_format: OneShot,
            parse_json: StringFn,
            parse_tape: TapeFn,
            free_parse: OneShot,
        }
        let large_css = "a { color: red; }\n".repeat(500);
        let large_svelte = format!(
            "{}<style>a {{ margin: 0 auto; }}</style>\n",
            "<p>{a + b}</p>\n".repeat(200)
        );
        let css = [
            "a { color:red }",
            "a {",
            large_css.as_str(),
            "@media (min-width:1px) { b { margin:0 auto } }",
            "c { content:'\\41' }",
            "",
        ];
        let svelte = [
            "<script>let x=[1,2]</script>\n<p>{ x }</p>\n<style>p { color:red }</style>",
            "<style>a {</style>",
            "<p>no style</p>",
            large_svelte.as_str(),
            "<script>let = ;</script><style>a { color:red }</style>",
            "<div><style>b { color:blue }</style></div>\n<style>c { top:0 }</style>",
        ];
        let typescript = ["const   x=[1,2]", "const = ;", "let y = a => b"];
        let engines = [
            Engine {
                label: "css",
                sources: &css,
                format: css_engine::format,
                free_format: tsv_css::format,
                parse_json: css_json,
                parse_tape: css_engine::parse_tape,
                free_parse: tsv_css::parse_to_json,
            },
            Engine {
                label: "svelte",
                sources: &svelte,
                format: svelte_engine::format,
                free_format: tsv_svelte::format,
                parse_json: svelte_json,
                parse_tape: svelte_engine::parse_tape,
                free_parse: tsv_svelte::parse_to_json,
            },
            Engine {
                label: "typescript",
                sources: &typescript,
                format: typescript_engine::format,
                free_format: tsv_ts::format,
                parse_json: typescript_json,
                parse_tape: typescript_engine::parse_tape,
                free_parse: tsv_ts::parse_to_json,
            },
        ];
        // twice over, so the second pass runs every document on stores the first warmed
        for pass in 0..2 {
            for index in 0..css.len() {
                for engine in &engines {
                    let Some(source) = engine.sources.get(index) else {
                        continue;
                    };
                    let label = engine.label;
                    let expected_format = on_fresh_thread(engine.free_format, source);
                    assert_eq!(
                        at_default(engine.format, source),
                        expected_format,
                        "{label} format, pass {pass}: {source:?}"
                    );
                    assert_eq!(
                        (engine.free_format)(source).map_err(|e| Failure::parse(&e)),
                        expected_format,
                        "{label} free format, pass {pass}: {source:?}"
                    );
                    let expected_parse = on_fresh_thread(engine.free_parse, source);
                    assert_eq!(
                        at_default(engine.parse_json, source),
                        expected_parse,
                        "{label} parse, pass {pass}: {source:?}"
                    );
                    assert_eq!(
                        (engine.free_parse)(source).map_err(|e| Failure::parse(&e)),
                        expected_parse,
                        "{label} free parse, pass {pass}: {source:?}"
                    );
                    let source_owned = (*source).to_owned();
                    let language: &'static str = match label {
                        "css" => "css",
                        "svelte" => "svelte",
                        _ => "typescript",
                    };
                    let expected_tape =
                        std::thread::spawn(move || writer_tape(language, &source_owned))
                            .join()
                            .expect("the oracle thread panicked");
                    assert_eq!(
                        (engine.parse_tape)(source, None, None),
                        expected_tape,
                        "{label} tape, pass {pass}: {source:?}"
                    );
                }
            }
        }
    }

    // --- multibyte source survives the JS-string marshalling + char-offset boundary ---

    #[test]
    #[cfg(all(feature = "format", feature = "parse"))]
    fn parse_and_format_preserve_multibyte_source() {
        // napi-rs marshals JS strings in/out and the AST carries char offsets;
        // this is the same boundary risk tsv_ffi's same-named test guards.
        let src = "const x = '€🦀';\n";
        let tape = typescript_engine::parse_tape(src, None, None).unwrap();
        assert_eq!(
            Ok(tape),
            writer_tape("typescript", src),
            "the tape of the source"
        );
        let formatted = at_default(typescript_engine::format, src).unwrap();
        assert!(
            formatted.contains("€🦀"),
            "multibyte content lost: {formatted}"
        );
        // Re-formatting is stable (idempotent) across the boundary.
        assert_eq!(
            at_default(typescript_engine::format, &formatted).unwrap(),
            formatted,
            "re-format not idempotent across the boundary"
        );
    }

    // --- discovery: the IgnoreStack wrapper delegates, and `None` is undefined ---

    #[test]
    #[cfg(feature = "format")]
    fn ignore_stack_layers_and_verdicts() -> napi::Result<()> {
        let mut stack = IgnoreStack::new()?;
        assert!(!stack.is_ignored("dist".to_owned(), true)?);
        stack.push_gitignore(String::new(), "dist/\n".to_owned())?;
        assert!(stack.is_ignored("dist".to_owned(), true)?);
        assert!(!stack.is_ignored("src/a.ts".to_owned(), false)?);
        assert_eq!(
            stack.classify_dir("node_modules".to_owned(), false)?,
            "prune"
        );
        assert_eq!(stack.classify_dir("src".to_owned(), false)?, "descend");
        assert!(stack.should_format_file("src/a.ts".to_owned())?);
        assert!(!stack.should_format_file("src/a.txt".to_owned())?);
        assert!(stack.is_path_pruned("node_modules/x.ts".to_owned())?);
        stack.pop_gitignore()?;
        assert!(!stack.is_ignored("dist".to_owned(), true)?);
        Ok(())
    }

    /// The maybe-a-warning methods must yield JS `undefined`, not `null`, for
    /// the none arm — wasm-bindgen's shape, which this package promises. The
    /// `Either::B` variant is what encodes that, so this pins the variant
    /// rather than the JS value (which only `test_napi_npm.ts` can observe).
    #[test]
    #[cfg(feature = "format")]
    fn absent_warnings_are_the_undefined_variant() -> napi::Result<()> {
        let stack = IgnoreStack::new()?;
        assert!(matches!(
            stack.unsupported_extension_error("a.ts".to_owned())?,
            Either::B(())
        ));
        assert!(matches!(
            stack.unsupported_extension_error("a.txt".to_owned())?,
            Either::A(_)
        ));
        assert!(matches!(
            stack.prettierignore_shadowed_warning("d".to_owned(), true, false, false)?,
            Either::B(())
        ));
        assert!(matches!(
            stack.prettierignore_outside_repo_warning("d".to_owned(), true, true, false)?,
            Either::B(())
        ));
        assert!(matches!(
            stack.path_shadow_warning("dist/a.ts".to_owned(), None)?,
            Either::B(())
        ));
        let mut loose = IgnoreStack::new()?;
        loose.push_formatignore(String::new(), "!dist/a.ts\n".to_owned())?;
        assert!(matches!(
            loose.path_shadow_warning("dist/a.ts".to_owned(), None)?,
            Either::A(_)
        ));
        Ok(())
    }

    // --- a caught panic: `panic: <payload>`, napi-rs's GenericFailure status ---

    /// What every export hands napi-rs for a panic in its body: the C FFI's text, the
    /// status napi-rs's own catch uses (the JS error's `code`), and a body that does not
    /// panic passed through as it returned.
    #[test]
    fn catch_panic_renders_the_ffi_text() {
        let caught = catch_panic(|| -> napi::Result<()> { panic!("boom inside {}", "the export") })
            .unwrap_err();
        assert_eq!(caught.reason, "panic: boom inside the export");
        assert_eq!(caught.status, napi::Status::GenericFailure);
        let caught =
            catch_panic(|| -> napi::Result<()> { std::panic::panic_any(7_i32) }).unwrap_err();
        assert_eq!(caught.reason, "panic: <unknown>");
        assert_eq!(catch_panic(|| Ok(3)).ok(), Some(3));
        let refused =
            catch_panic(|| -> napi::Result<()> { Err(napi::Error::from_reason("refused")) })
                .unwrap_err();
        assert_eq!(refused.reason, "refused");
    }
}
