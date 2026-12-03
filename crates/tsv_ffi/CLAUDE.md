# tsv_ffi

> C ABI bindings for `tsv`. Builds to `libtsv_ffi.{so,dylib,dll}` (cdylib) for use from any FFI-capable language.

## Architecture Position

Depends on `tsv_ts`, `tsv_css`, `tsv_svelte`. The C-ABI path, for Deno FFI, Python `ctypes`, and any other C-FFI host. Sibling binding crates: [`tsv_wasm`](../tsv_wasm/) (WebAssembly) and [`tsv_napi`](../tsv_napi/) (N-API — what Node/Bun use instead, no C-FFI glue).

The bindings parse into per-thread stores (each language crate's `__private::with_stores`), kept warm between calls rather than allocated fresh per call: they are invoked once per file in tight loops, and per-call malloc/free churns the system allocator's heap high-water measurably through a host FFI layer. The `format` path also reuses a **per-thread doc arena** (`tsv_lang::doc::arena::with_doc_arena`, the same shape over `DocArena`, calling each language's `format_folded_in` — the fold ahead of the parse hands its line verdict to the printer, so a document is walked once): `tsv_lang`'s one slot per thread, which the language crates' free `format` functions share (they park it back capped; this path parks it uncapped). The format body is [`tsv_binding`](../tsv_binding/)'s `parse_format!`, one copy for all three bindings. This crate's `format` feature maps to `tsv_binding/format`, which reaches `tsv_lang`'s doc-arena slot and the line-terminator fold `parse_format!` runs through `tsv_binding`'s re-export, so this crate has no `tsv_lang` edge of its own.

**The per-thread stores and doc arena keep the capacity their thread's largest input grew, by design.** Each only rewinds between calls — the reuse above — and there is no trim entry point: the per-file loop that capacity serves is the loop a trim would be paid from. A host releases it by ending the thread its calls ran on (a worker it then retires), which drops that thread's stores and arena with it.

Build/usage commands live in [../../CLAUDE.md §JS Bindings](../../CLAUDE.md#js-bindings).

## Features

Mirrors `tsv_wasm`'s split so the bench can size scope-matched native artifacts:

- `format` (default) — `tsv_format_<lang>` exports
- `parse` (default) — `tsv_parse_<lang>` + `tsv_parse_internal_<lang>` + `tsv_parse_tape_<lang>` exports (and `tsv_free_tape`), the `json` layer on each language crate (`tsv_parse_<lang>`'s), the writers' tape copies (each language crate's `_tape`, `tsv_parse_tape_<lang>`'s), and `tsv_binding/tape` (the parked sink they write into)

The default (both features) is the full `libtsv_ffi` any FFI host links; the bench's perf rows load its profile-guided build (`npm run build:bench:pgo`, trained as itself through the bench's FFI wrapper, every export by name — the row's parse is the tape export decoded through the facade, `benches/js/lib/ffi.ts`). The size table also reports two subset builds, plain, each in its own target dir so they don't clobber the full lib: `--no-default-features --features format` (the native mirror of `@fuzdev/tsv-format-wasm`, no wire-JSON layer, scope-matched to oxfmt) and `--no-default-features --features parse` (the mirror of `@fuzdev/tsv-parse-wasm`, printers dropped, scope-matched to oxc-parser). See `npm run build:ffi:format` / `build:ffi:parse` — built by `build:bench` (its `build:bench:deno` leg) and `build:ffi:all`, neither of which the gate runs, so `npm run typecheck:features` (in `check`) `cargo check`s each half on its own.

## Public API

The `lang_bindings!` macro generates four `extern "C"` functions per language (svelte, typescript, css) — the full default build; the `format`/`parse` features gate which are emitted (see [Features](#features) above):

- `tsv_parse_<lang>` — the span-only JSON AST (`start`/`end` offsets, no per-node `loc`; Svelte also no `name_loc`) — the one parse wire every binding emits, as JSON from this binding alone (the npm engines hand it over as the tape). See [../tsv_ts/CLAUDE.md](../tsv_ts/CLAUDE.md) §Public API. The `loc`-bearing wire has no C-ABI export; the corpus tools ask `tsv_debug loc_wires --stdin` for it.
- `tsv_parse_internal_<lang>` — Empty payload (`*out_len == 0` with `TSV_STATUS_OK`; benchmark-only; AST is built but not converted/serialized — `std::hint::black_box` prevents elision)
- `tsv_parse_tape_<lang>` — the tape, the binary parse wire ([../../docs/tape_format.md](../../docs/tape_format.md)): `tsv_parse_<lang>`'s wire written by the language's wire writer straight into words (its tape copy, through `tsv_binding`'s `parse_tape!`), `*out_len` its length in bytes. The one export whose payload is not a byte allocation — see the free rule below
- `tsv_format_<lang>` — Formatted source

Plus `tsv_free(ptr, len)` for deallocation, and `tsv_free_tape(ptr, len)` for a `tsv_parse_tape_*` payload.

### The uniform signature

Every return-pointer function has the same shape:

```c
uint8_t *tsv_<op>_<lang>(const uint8_t *source_ptr, size_t source_len,
                         uint32_t source_type, size_t *out_len,
                         uint32_t *out_status);
```

One export per (language, operation): there is no goalless twin of a goal-aware
export, and no arity that varies by language. A host writes one call shape and
one symbol table.

`source_type` is the parse goal — `0` = Module, `1` = Script, `2` = unspecified;
any other code is an error, never a silent default. At Script goal `await` is an
ordinary identifier, so a top-level `await` with an operand is a syntax error — as
are top-level `import`/`export` declarations, `import.meta` and a top-level `for await`.

- **Code `2`** says the caller named **no** source type, and is accepted by the
  **format exports only**, on every language: a formatter answers it with the module
  grammar retried as a script (`tsv_ts::__private::parse_with_goal_or_fallback_into` — see
  [../../docs/cli.md §Multi-File Formatting](../../docs/cli.md#multi-file-formatting)),
  and a goalless one has nothing to answer at all, while a parse export's wire carries
  a `Program.sourceType` that one settled grammar has to produce.
- **Svelte and CSS REJECT code `1`** rather than ignoring it: Svelte hard-wires
  `Module` and CSS has no goal axis, so the caller asked for something that cannot be
  honored and is told — the stance `tsv_wasm`'s flat exports and the npm facade's
  options reader share (see [../tsv_wasm/CLAUDE.md](../tsv_wasm/CLAUDE.md) §Format
  Options).

`tsv_napi` and `tsv_wasm` spell the axis as a trailing optional `sourceType` string.
Each binding has its own `lang_bindings!`, but all three build their bodies from the
**same** [`tsv_binding`](../tsv_binding/) macros (`parse_internal!` / `parse_format!` / `parse_tape!` in
all three, `parse_convert!` — the JSON wire — in `tsv_ffi` alone, and `parse_imports_json!` in
`tsv_napi` and `tsv_wasm`, over one `goal_allowed!` tag), so which languages have a goal axis is
one fact in one place and coverage is identical by construction.

## Memory & Safety Contract

- **Allocation**: tsv allocates returned buffers as `Box<[u8]>` (the tape family's as `Box<[u32]>`, below) and leaks them via `Box::into_raw`. Length is written to `*out_len`.
- **Free**: Caller MUST call `tsv_free(ptr, *out_len)` exactly once per returned pointer (`tsv_free_tape` for a `tsv_parse_tape_*` one, below). `tsv_free` no-ops on null or zero length.
- **The tape family's word ABI**: a `tsv_parse_tape_*` payload — the tape, or on an error status the same `{"error": …}` JSON — is a `Box<[u32]>` (`words_to_ptr`): 4-aligned by its type, so a host can view the tape's words in place, its last word zero-padded past `*out_len` bytes. It keeps the uniform signature (the `*mut u8` is the words' address) and is freed by `tsv_free_tape(ptr, *out_len)`, which rebuilds the `ceil(len / 4)`-word box — never by `tsv_free`, whose byte box would be the wrong layout. One free function per family whatever the status, so a caller never picks the free by the verdict.
- **Source buffer**: `source_ptr` must be readable for `source_len` bytes, and the buffer must not be mutated until the call returns. The bytes need not be valid UTF-8: invalid UTF-8 is reported through `TSV_STATUS_ERROR` (`{"error": "Invalid UTF-8: ..."}`), not a crash. A null `source_ptr` with `source_len == 0` is accepted as the empty source (FFI hosts commonly pass (null, 0) for an empty buffer); null with a non-zero length is an error.
- **Out-params**: `out_len` must point to a properly aligned `size_t` and `out_status` to a properly aligned `uint32_t`, each valid for writes, and neither may overlap the source buffer (both are written while it is still being read).
- **Errors: the status word, never the payload.** `*out_status` receives `TSV_STATUS_OK` (0) or `TSV_STATUS_ERROR` (1), written exactly once per call alongside `*out_len` — one site per payload form writes both (`bytes_to_ptr`, and `words_to_ptr` for the tape family), so they cannot disagree about which call they describe. That word is the whole verdict. A failed call's payload IS a `{"error": "..."}` JSON object with a valid pointer the caller still must free, but a caller must not sniff for it: formatted output is arbitrary source text, so no prefix test is sound in general. `tsv_parse_internal_*` is the sharpest case — its success payload is empty, carrying no shape to read a verdict off at all.
- **Panic safety**: Every entry point wraps the work in `std::panic::catch_unwind`. Built with `panic = "unwind"`, a panic is caught and reported as `TSV_STATUS_ERROR` with a `{"error": "panic: ..."}` payload (`tsv_binding::format_panic`, the text the N-API addon throws too); under `panic = "abort"` profiles it still aborts.

## Files

- `src/lib.rs` — All bindings: the `lang_bindings!` macro (its bodies the shared `tsv_binding` macros — `parse_convert!` / `parse_internal!` / `parse_tape!` for the parse exports, `parse_format!` carrying the format path's `Option<Goal>` — with `ffi_source_type` decoding the `u32` code per `tsv_binding::Family`), the three `lang_bindings!` invocations, the `TSV_STATUS_*` constants, source-extraction helpers, `tsv_free` and `tsv_free_tape`, and a `#[cfg(test)]` module. The panic test panics inside `tsv_ts::__private::with_stores`; the format export reaches the doc arena through the macros
- `Cargo.toml` — `crate-type = ["cdylib"]`; `unsafe_code = "deny"`, not the workspace's `forbid` — each item that needs `unsafe` (every `unsafe fn`, and in edition 2024 every `#[unsafe(no_mangle)]` export) lifts it with its own `#[expect(unsafe_code, reason = "…")]` (inside `lang_bindings!` for the generated exports), so the unsafe surface is that enumerated list and any other site is a compile error; `clippy::undocumented_unsafe_blocks = "warn"`, so every `unsafe` block carries a `// SAFETY:` comment saying why it upholds the function's `# Safety` contract; deps include `tsv_binding` (`format` → `tsv_binding/format`, `parse` → `tsv_binding/tape`)

The in-crate test module drives every entry point in-process (real
alloc → write `out_len`/`out_status` → `tsv_free` round-trip): the happy
path per language, the error status on invalid syntax, the goal axis and its three
refusals (an unknown code; a script goal on a goalless language; the unspecified
code on a parse export) beside the fallback that code answers, the invalid-UTF-8 path,
empty input, `tsv_free` null/zero no-ops, and the tape family against its
language's own writer's tape (its errors the JSON export's, in a word payload freed by
`tsv_free_tape`). Its
`call_raw` helper pins the one
direction of status↔payload agreement that is a contract — an error status must
carry an `{"error": …}` payload — and deliberately leaves the converse unasserted,
since asserting a success payload *isn't* an error object would rebuild the content
sniff the status channel exists to retire. It runs under `cargo test` (so CI's
`check` job exercises the native binding — the Deno/WASM smoke paths don't).
