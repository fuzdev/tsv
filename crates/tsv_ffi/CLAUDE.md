# tsv_ffi

> C ABI bindings for `tsv`. Builds to `libtsv_ffi.{so,dylib,dll}` (cdylib) for use from any FFI-capable language.

## Architecture Position

Depends on `tsv_ts`, `tsv_css`, `tsv_svelte`. The C-ABI path, for Deno FFI, Python `ctypes`, and any other C-FFI host. Sibling binding crates: [`tsv_wasm`](../tsv_wasm/) (WebAssembly) and [`tsv_napi`](../tsv_napi/) (N-API — what Node/Bun use instead, no C-FFI glue).

- **What an export does, which languages have a goal axis**: read [`tsv_binding`](../tsv_binding/CLAUDE.md), whose macros every export body is built from.
- **What a caller must hold, and how a payload is allocated**: read `src/lib.rs`'s module doc, then the rules below.
- **The tape**: read [../../docs/tape_format.md](../../docs/tape_format.md).
- **The one caller in this repo**: `benches/js/lib/ffi.ts`.
- **The build commands**: [../../CLAUDE.md §JS Bindings](../../CLAUDE.md#js-bindings).

**The per-thread stores and doc arena keep the capacity their thread's largest input grew, by design**, and so does the parked tape sink. Each only rewinds between calls, and there is no trim entry point: the per-file loop that capacity serves is the loop a trim would be paid from. A host releases it by ending the thread its calls ran on (a worker it then retires).

## The uniform signature

Every export that returns a payload takes the same six arguments, `(source_ptr, source_len, source_type, dialect, out_len, out_status)`, and returns `*mut u8`. One export per (language, operation): there is no goalless twin of a goal-aware export, and no arity that varies by language. A host writes one call shape and one symbol table.

- **There is no C header.** `benches/js/lib/ffi.ts` restates the symbol names, the argument list, the `SOURCE_TYPE_*` and `DIALECT_*` codes and `TSV_STATUS_OK` by hand, and nothing checks the argument list against this crate: change both.
- **`source_type` is the parse goal**: `0` = module, `1` = script, `2` = unspecified; any other code is an error, never a silent default. **Code `2`** (no source type named) is accepted by the **format exports only**, and **Svelte and CSS REJECT code `1`** rather than ignoring it. Code `0` is accepted on every language: a `u32` argument can't be left out. The reasons are on `ffi_source_type`.
- **`dialect` says whether a TypeScript export reads TypeScript or JS**: `0` = ts, `1` = js; any other code is an error. There is no unspecified code, since an unnamed dialect is TypeScript on every surface. **Svelte and CSS REJECT code `1`**, as they do a script goal: a Svelte document's own `lang` names its scripts' dialect. Code `1` is no check that a source is JS: type annotations are still accepted.
- The `loc`-bearing wire has no C-ABI export; the corpus tools ask `tsv_debug loc_wires --stdin` for it.

## Memory & Safety Contract

- **Free**: Caller MUST call `tsv_free(ptr, *out_len)` exactly once per returned pointer, on the error path too — `tsv_free_tape` for a `tsv_parse_tape_*` one. `tsv_free` no-ops on null or zero length.
- **One free function per family whatever the status**, so a caller never picks the free by the verdict. A `tsv_parse_tape_*` payload, its error JSON included, is a `Box<[u32]>` (4-aligned, so a host can view the tape's words in place); its `*out_len` is still a length in BYTES, the last word zero-padded past it, and `tsv_free_tape` takes that byte length. Every other payload is a `Box<[u8]>`. Freeing one with the other's function is the wrong layout.
- **Source buffer**: `source_ptr` must be readable for `source_len` bytes, and the buffer must not be mutated until the call returns.
- **Out-params**: `out_len` must point to a properly aligned `size_t` and `out_status` to a properly aligned `uint32_t`, each valid for writes, and neither may overlap the source buffer (both are written while it is still being read).
- **Errors: the status word, never the payload.** `*out_status` is written exactly once per call alongside `*out_len` — one site per payload form writes both (`bytes_to_ptr`, and `words_to_ptr` for the tape family), so they cannot disagree about which call they describe. A failed call's payload IS a `{"error": "..."}` JSON object, but a caller must not sniff for it: formatted output is arbitrary source text, so no prefix test is sound in general.
- **Panic safety**: Every entry point wraps the work in `std::panic::catch_unwind`. Built with `panic = "unwind"`, a panic is reported as an error status with a `{"error": "panic: ..."}` payload, and the thread stays usable, because each per-thread slot is empty while a call runs ([tsv_binding §Abort safety](../tsv_binding/CLAUDE.md#abort-safety-take-and-park)); under `panic = "abort"` profiles, `release` among them, it aborts the host. A stack overflow aborts it under any profile ([docs/cli.md §Recursion Depth](../../docs/cli.md#recursion-depth)).
- **Every item that needs `unsafe` lifts the lint itself** with `#[expect(unsafe_code, reason = "…")]`, so the unsafe surface is that enumerated list and any other site is a compile error, and every `unsafe` block carries a `// SAFETY:` comment saying why it upholds the function's `# Safety` contract. Never widen it to a crate-level `allow`.

## Features

`format` and `parse`, both default. The single-feature builds exist for the bench's size table (`npm run build:ffi:format` / `build:ffi:parse`), and the gate runs neither, so `npm run typecheck:features` (in `check`) is what keeps each half compiling alone.

## Tests

`npm run check` runs this crate's `cargo test`, which calls the exports through their raw pointers; nothing there loads the library from a host. After a change to a symbol or the signature, run `deno task typecheck:deno`, then `deno task smoke`, which loads the library `npm run build:bench:pgo` builds through `benches/js/lib/ffi.ts` (it runs the bench's other tools too, so it also needs `npm run bench:install` and `npm run build:wasm:all:deno`).
