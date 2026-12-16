# tsv_napi

> N-API bindings for `tsv`. Builds to a `cdylib` (`libtsv_napi.{so,dylib,dll}`) loaded by Node.js / Bun as a native addon, via [napi-rs](https://napi.rs).

## Architecture Position

Depends on `tsv_ts`, `tsv_css`, `tsv_svelte`. The **Node/Bun** sibling of the binding trio: [`tsv_ffi`](../tsv_ffi/) is Deno's C-FFI path (`Deno.dlopen`), [`tsv_wasm`](../tsv_wasm/) is the universal WASM path, and `tsv_napi` is the native path for the N-API runtimes. Same engine, same `lang_bindings!` shape, different binding boundary.

This is a **tsv-scoped carve-out** from the ecosystem N-API deferral — **not** an ecosystem-wide flip.

Like `tsv_ffi`, the bindings parse into per-thread stores (each language crate's `__private::with_stores`) kept warm between calls rather than allocated fresh per call — the bindings are invoked once per file in tight loops, and per-call malloc/free churns the system allocator's heap high-water in a way that is measurable through a binding layer. The `format` path also reuses a **per-thread doc arena** (`tsv_lang::doc::arena::with_doc_arena`, the same shape over `DocArena`, calling each language's `format_folded_in` — the fold ahead of the parse hands its line verdict to the printer, so a document is walked once): `tsv_lang`'s one slot per thread, shared with the language crates' free `format` functions (they park it back capped; this path parks it uncapped), so there's one copy of the subtle reuse/soundness contract, not one per caller. The format body is the shared [`tsv_binding`](../tsv_binding/) crate's `parse_format!` (used by all three bindings — `tsv_ffi`, `tsv_napi`, and `tsv_wasm`). This crate's `format` feature maps to `tsv_binding/format`, which reaches the slot and the line-terminator fold `parse_format!` runs through `tsv_binding`'s re-export; the crate's own `tsv_lang` edge is the panic probe's alone (it panics inside the doc arena).

Build/usage commands live in [../../CLAUDE.md §JS Bindings](../../CLAUDE.md#js-bindings).

## Local build & CI

A single-platform local build (`npm run build:napi` → `cargo build -p tsv_napi --profile napi`, into `target/napi/`) is the local addon; `npm run test:napi` builds and loads the same profile with the panic probe compiled in (`npm run build:napi:probe`, `--features panic_probe`); the **Node and Bun** benchmark runners load the profile-guided build of the same profile instead (`npm run build:bench:pgo`; `benches/js/lib/napi.ts` opens it from `.pgo/bench/` directly via `process.dlopen` — no `.node` rename). CI builds and boundary-tests the addon per OS (the `platforms` job runs `npm run test:napi` + `npm run test:napi:npm` on macOS + Windows; the `artifacts` job runs `npm run test:napi:npm` on Linux — the only PR runner that reaches `platform.cjs`'s `is_musl()` branch). The cross-platform publish is the tag-triggered matrix workflow (see §Release), which publishes the WASM packages beside it; the single-machine `npm run release` only gates and tags. The native set is expected to eventually **subsume** the WASM path as tsv's primary native distribution.

## Features

Mirrors `tsv_ffi` / `tsv_wasm`:

- `format` (default) — `format_<lang>` exports
- `parse` (default) — `parse_tape_<lang>` exports, the writers' tape copies (each language crate's `_tape`), and `tsv_binding/tape` (the parked sink they write into). No export emits the JSON wire
- `strip` (default) — the `strip_typescript` export (the type strip, `tsv_ts::strip`), as `tsv_wasm`'s `strip` feature adds it to `@fuzdev/tsv-wasm`
- `imports` (default) — the `parse_imports_typescript` / `parse_imports_svelte` exports (the import records, `tsv_ts::parse_imports` / `tsv_svelte::parse_imports`), as `tsv_wasm`'s `imports` feature adds them; enables `tsv_ts/json` for the records' writer
- `bench` (never default, implies `parse`) — the benchmark-only `parse_internal_<lang>` exports. No shipped build passes it, and so no bench build: the bench's N-API rows time the shipped addon (`npm run build:bench:pgo`), so no Node or Bun row times `parse_internal` — Deno's C FFI and the WASM bench bundles carry the `-internal` rows. `build:napi:corpus` passes it, for the conformance tools that read an accept-or-reject verdict without paying for a tree (`conformance:ts-repo`, `skip_triage`). `npm run test`'s second leg runs the `bench`-gated unit tests here and in `tsv_wasm` (`cargo test --workspace` builds default features)
- `panic_probe` (test-only, never default) — the `__panic_probe` and `__panic_probe_any` exports driving the panic-contract test; see §Marshalling & errors

Unlike `tsv_ffi`'s and `tsv_wasm`'s, **no build task produces a single-feature `tsv_napi`** — the addon always ships every default feature, and the split exists so the crate mirrors its siblings. `npm run typecheck:features` (in `check`) `cargo check`s each feature on its own, so the declared sets can't rot unbuilt; neither `cargo check --workspace` (features unified, defaults ON) nor clippy's `--all-features` union sees a subset.

## Public API

The `lang_bindings!` macro generates three `#[napi]` functions per language (svelte, typescript, css); the `format`/`parse` features gate which are emitted:

- `parse_internal_<lang>(source, sourceType?) -> undefined | {ok: false, error}` — parses without converting (benchmark-only; `black_box` prevents elision). Only under the `bench` feature, which no shipped addon has
- `parse_tape_<lang>(source, sourceType?, into?) -> number | Uint32Array | {ok: false, error}` — the tape, the binary parse wire ([../../docs/tape_format.md](../../docs/tape_format.md)): the span-only wire (`start`/`end` offsets, no per-node `loc`; Svelte also no `name_loc` — the one parse wire every binding emits, see [../tsv_ts/CLAUDE.md](../tsv_ts/CLAUDE.md) §Public API) written by the language's wire writer straight into words (its tape copy, through `tsv_binding`'s `parse_tape!`), lent from the parked sink and copied once to a buffer the JS engine owns: into `into`, a `Buffer` the caller passes, when it holds the whole tape — the export then returns the count of words written and leaves the bytes past them as they were — and otherwise into a fresh `Uint32Array` (napi-rs's `Uint32ArraySlice::copy_from`), 4-aligned by type, leaving `into` untouched. `into` is a `Buffer` because napi-rs lends a `Buffer`'s bytes to Rust safely (`BufferSlice`'s `DerefMut`) and a typed array's only through `unsafe`, which this crate writes none of. The loader passes its one reused buffer (§The npm packages); omitted, every tape is a fresh array. A copy on purpose: an external arraybuffer over the addon's allocation (`Uint32Array::new`) is freed only by a napi finalizer that runs once the event loop turns, so a synchronous loop of parses would hold every tape it made until it yielded, out of the garbage collector's reach (`gc()` frees none of it, on Node or Bun). The array is padded to a whole word; the tape's exact bytes are its header's length. Engine plumbing: the loader's facade decodes it, and no published name is it
- `format_<lang>(source, sourceType?) -> string | {ok: false, error}` — formatted source

A failure the source causes — a parse failure, a depth refusal, a format's refusal — is the `{ok: false, error}` RETURNED in the product's place (§Marshalling & errors); only an argument refusal, the size cap and a caught panic throw.

Every one takes the parse goal as a **trailing optional argument**
(`"script"` / `"module"`) — one export per (language, operation), with no goalless
twin to pick between. Omitted or `undefined` means **none named**, which the two
families answer differently: a parse reads it as `module` (its wire's
`Program.sourceType` is a claim one settled grammar has to produce), a format as the
module grammar retried as a script (`tsv_ts::__private::parse_with_goal_or_fallback_into`, via
`tsv_binding`'s `parse_ast_for_format!`) — so a legacy sloppy script formats through
`format_typescript(source)` with no argument at all, while anything the module
grammar accepts is never reinterpreted. A set value is exact on both. See
[../../docs/cli.md §Multi-File Formatting](../../docs/cli.md#multi-file-formatting). **Svelte and CSS
REJECT a set source type** rather than ignoring it: Svelte hard-wires `Module`
and CSS has no goal axis, so a caller passing one asked for something that cannot
be honored and is told — the same stance `tsv_wasm`'s flat exports and the npm facade's
options reader take. The source type shapes only the parse the
formatter runs; formatting itself is non-configurable.

JS export names are kept **snake_case** via `#[napi(js_name = "…")]` (napi-rs would otherwise camelCase them) so the addon's names match `tsv_wasm`'s. The per-call shape matches too: `tsv_wasm`'s raw exports take the same trailing optional source type, and `tsv_ffi` spells it as a `u32` code. Coverage matches — each binding has its own `lang_bindings!`, but all three build their bodies from the **same** [`tsv_binding`](../tsv_binding/) macros (`parse_internal!` (here under `bench`) / `parse_format!` / `parse_tape!` in all three, `parse_convert!` — the JSON wire — in `tsv_ffi` alone (here only in a test), and `parse_imports_json!` here and in `tsv_wasm`, over one `goal_allowed!` tag), so which languages have a goal axis is one fact in one place. The published `@fuzdev/tsv` loader wraps the addon in the same `(source, options?)` facade the wasm packages publish — see §The npm packages.

Outside the macro, the `strip` feature exports **`strip_typescript(source, sourceType?)`** — the trailing optional source type every export takes, read as the format exports read it (`Family::Strip`: unset is none named, the module grammar retried as a script) — returning the JS, a parse failure as the parse exports return one, and a refusal as `{ok: false, error}` with `kind: 'refused'`, its `construct` and its span (`Failure::Returned` over the refusal's `Error::to_report`, the object `tsv_wasm` builds), which the loader's facade (`api_strip.js`) checks and hands back ([../tsv_wasm/CLAUDE.md](../tsv_wasm/CLAUDE.md) §The npm Facade).

Outside the macro, the `imports` feature exports **`parse_imports_typescript(source, sourceType?)`** and **`parse_imports_svelte(source, sourceType?)`** — the TypeScript source type read as the strip reads it (`Family::Imports`), Svelte refusing a set one — returning the records as the JSON string `tsv_ts::__private::write_imports_json_string` writes in the language's `WIRE_COORDINATES` (the loader's facade, `api_imports.js`, `JSON.parse`s it), or a parse failure as the parse exports return one. Their engine halves (`parse_imports_typescript_engine` / `parse_imports_svelte_engine`) are `tsv_binding`'s `parse_imports_json!`, the body `tsv_wasm`'s two exports share.

Outside the macro and every feature, **`addon_version()`** returns the crate's `CARGO_PKG_VERSION` — the workspace version every published package carries. Engine plumbing like `parse_tape_*` (no package entry exports it, and `tsv_wasm` has no twin: a WASM package carries its engine and its decoder in one package, so there is no pair to mismatch): the loader's `addon.js` compares it with its own staged version at load (§The npm packages).

Outside the macro, the `format` feature also exports **`IgnoreStack`** — a `#[napi]` class over `tsv_ignore::IgnoreStack` plus the `tsv_discover` verdicts, method for method with `tsv_wasm`'s `#[wasm_bindgen]` twin (see [../tsv_wasm/CLAUDE.md](../tsv_wasm/CLAUDE.md) §Discovery Matcher + Policy). ⚠️ Its maybe-a-warning methods return **`Either<String, Undefined>`, not `Option<String>`**: napi-rs maps `None` to JS `null` where wasm-bindgen maps it to `undefined`, and a package that exists to be swapped for the other must not change which one a caller sees. `Undefined` is napi-rs's `()`, so the none arm allocates nothing. Two tests pin it — the in-crate one on the `Either::B` variant, `scripts/test_napi_npm.ts` on the JS value, since only the latter can observe it. The `loose_root` ARGUMENT stays `Option<String>`, whose conversion reads `null` and `undefined` alike as none — what wasm-bindgen's does — so both packages declare it `loose_root?: string | null` (`npm run typecheck:packages` pins the one type in each).

## The npm packages: `@fuzdev/tsv` + platform packages

Staged by `npm run build:napi:packages` (`scripts/build_napi_packages.ts`)
into `crates/tsv_napi/pkg/` (gitignored). Every script the loader ships is ASCII, comments
included (`npm/*.js` / `npm/*.cjs`, held by `scripts/ascii_sources_test.ts`;
[docs/audits.md §ASCII Scripts](../../docs/audits.md#ascii-scripts-testnode-validateartifacts)):

- **`pkg/napi/` — `@fuzdev/tsv`**, the loader: two entries — the root `npm/index.js` +
  `npm/index.d.ts` (format, strip, imports, `IgnoreStack`) and the `./parse` entry
  `npm/parse.js` + `npm/parse.d.ts` (the parse family, over the tape route) — over
  `npm/addon.js` (the triple resolve, the platform `require` and its load error, imported by
  both entries so the addon loads once), `npm/tape_buffer.js` (the reused tape buffer, the
  `./parse` entry's), `npm/platform.cjs` (triple detection, shared by
  `addon.js` and `bin.cjs`) + `npm/bin.cjs` (the `tsv` bin — a dispatcher, see below) +
  `npm/README.md` + the generated `version.js` (the package version, written at staging, never
  copied) + the facade with its parse, strip and imports halves (`api.js` / `api_parse.js` /
  `api_strip.js` / `api_imports.js`, `locations.js` + `locations_core.js`, the tape route's `tape_engine.js` + `tape_decode.js`, the declarations — `facade_format.d.ts` /
  `facade_parse.d.ts` / `facade_strip.d.ts` / `facade_imports.d.ts`,
  named apart from the modules they sit beside, `facade_error.d.ts`, `locations.d.ts`
  — and `tsv_wasm`'s `tsv_ast.d.ts` — the file table
  `scripts/npm_facade.ts` shares with the wasm staging), and
  `cli.js` (the JS CLI mirror, `bin.cjs`'s
  fallback) + a generated package.json pinning the platform packages as
  **exact-version `optionalDependencies`**. The staging directory is named
  for the binding (`napi`), not for the package — the published name is the
  bare `@fuzdev/tsv`, tsv's native distribution.
- **`pkg/<triple>/` — `@fuzdev/tsv-<triple>`**, one platform package per
  invocation: the built cdylib copied to `tsv_napi.node` (byte-identical
  rename, named for the crate it came from), the real `tsv_cli` binary copied
  to `tsv`/`tsv.exe` beside it (`release` profile — what `bin.cjs`
  execs), + a generated package.json whose `os`/`cpu`/`libc` fields drive
  install-time selection. Naming is the ecosystem-universal
  `<loader>-<dash triple>` shape (swc's). The set: `linux-x64-gnu`,
  `linux-arm64-gnu`, `linux-x64-musl`, `darwin-arm64`, `darwin-x64`, `win32-x64`.
  One per invocation by design — a machine can only have built its own triple; the
  release workflow runs the script once per matrix target with `--triple` —
  every row builds on its own architecture (the gnu/musl rows in pinned
  containers, the arm row on an arm runner, mac and Windows on native runners,
  `darwin-x64` on an Intel mac runner), never cross-compiled: each row trains and
  gates the binaries it ships where they run.

**The loader is ESM**, the same module system as the wasm packages — one
dialect across tsv's whole npm surface, which is what lets shared sources
(`locations.js`, `cli.js`) load unchanged in either package. `.node` binaries
have no ESM loader, so the platform addon rides a
`createRequire(import.meta.url)` shim (oxc-parser's shape); that shim and the
`tsv` bin's `bin.cjs` + `platform.cjs` (an ES-module entry would cost every run's startup) are
the only CommonJS. A CommonJS host reaches the package by dynamic `import()` — the
path every supported Node allows, and the one `test_napi_npm.ts` gates. It
detects the platform triple (`platform.cjs`: a `/lib/ld-musl-*` probe first,
which ends it on a stock glibc system; then, only if that hits, the libc
actually mapped into this process from `/proc/self/maps`, which is what
separates Alpine from a glibc host that merely has musl INSTALLED; and only if
the map says neither, `process.report`'s `glibcVersionRuntime`, trusted
positively — a runtime shipping no report, or a partial one, must not read as
musl. Cheapest question first, and each is able to end it; the three probes go
in as a bag, so `scripts/test_napi_npm.ts` drives the verdict over hosts no
runner has), requires `@fuzdev/tsv-<triple>`, and on failure throws an error
naming the triple, the prebuilt set, and `@fuzdev/tsv-wasm` as the universal
fallback. Once loaded, it compares the addon's `addon_version()` with its own version — `version.js`,
the one loader module staging WRITES rather than copies (`loader_version_module`, from the same
workspace version the package.json pins) — and throws on a mismatch, naming both versions and the
reinstall: the exact pins keep an ordinary install matched, but an override, a lockfile or a hand
install can still pair two releases, whose tape the decoder cannot read and whose format and strip
the facade does not describe. A string compare at import, read through the import graph — no
`require` beyond the addon's own, no file read.

**`@fuzdev/tsv` is the full native distribution; `@fuzdev/tsv-wasm` is the
fallback** — so parity runs the whole way, not just the engine calls. Same
export names, same `(source, options?)` bags, same error strings: the loader
publishes through the wasm packages' own facade (`api.js` / `api_parse.js` / `api_strip.js` /
`api_imports.js`, staged
in from `crates/tsv_wasm/npm/`), so there is one options reader for both, and
`scripts/test_napi_npm.ts` asserts the strings. `parse_<lang>` (from `@fuzdev/tsv/parse`) returns `{ok: true, ast}`, the span-only object
decoded from the addon's `parse_tape_<lang>` (`tape_engine.js`, the tape route
[../tsv_wasm/CLAUDE.md](../tsv_wasm/CLAUDE.md) §The npm Facade describes — the words written
into the loader's reused tape buffer, below) — the tree `JSON.parse` makes of the wire, but for a regex or
BigInt literal's `value`, acorn's `RegExp` / `bigint` where JSON holds `{}` / digits — (`{locations: true}` decodes the same tape with `loc` in the
native `--locations` wire's key order); a failure is
`{ok: false, error}`. No export emits the JSON wire itself. The root `index.js`
imports the format, strip and imports facade files and `parse.js` the parse half, each of
which sits beside it only once staged; the root loads no parse code and no decoder. The deliberately
absent exports are the four WASM lifecycle ones (the wasm `./parse` entries re-export three of
them, all but `wasm_module`, so they are absent from this `./parse` too) — `init()`/`init_sync()`
(nothing to initialize), `wasm_module` (no compiled module), and
`reinstantiate()` (no instance to poison; a native overflow is a process-fatal
SIGSEGV) — whose absence is itself the engine signal `cli.js` keys on, plus
`IgnoreStack`'s `free()` (with the glue's internal `__destroy_into_raw` behind it) and its `[Symbol.dispose]` alias, which a GC-managed
native object has no handle to need. That is the whole delta, and it is checked
as a SET rather than as prose: `scripts/test_napi_npm.ts` diffs the two
packages' export names, their `exports` subpaths (the wasm `./worker` is the lifecycle's
too), and the class's keys via `Reflect.ownKeys` — a
name-only walk would miss `[Symbol.dispose]`, which is half of what the
sentence above claims. It runs whenever the wasm package is staged AND fresh,
and SKIPS otherwise: `npm run test:napi:npm` does not build that package, and
an export set captured before the delta moved reads as clean. The diff is entry by entry
— the roots, then the two `./parse` entries, which differ by that lifecycle's three alone. No
package exports `parse_tape_*`, the engine plumbing the facade's `parse_<lang>` decodes
(`scripts/patch_npm_package.ts` keeps it out of the wasm entries — `ENGINE_ONLY_PREFIXES`),
and no package compiles `parse_internal_*` at all: it is the `bench` feature's, here and in
`tsv_wasm`, which no published build passes (`test_napi_npm.ts` asserts the platform addon
carries none; the wasm patch refuses a glue that does).

**The loader reuses one tape buffer** (`npm/tape_buffer.js`, `reuse_tape_buffer`, which
`parse.js` wraps the raw exports in before `create_tape_parse` sees them): every
`parse_tape_<lang>` call is handed the same `Buffer`, a tape that fits comes back as a
`Uint32Array` view of its first words, and one that does not comes back as a fresh array and
grows the buffer for the next call — so a parse loop stops paying a fresh zeroed allocation per
tape. The view is the tape only until the next call, which is safe because its one reader
decodes it at once and the decoder never lets a view escape: it copies every value it builds off
the tape and drops its views when a decode ends, so no result, failure or thrown error holds one
([../tsv_wasm/CLAUDE.md](../tsv_wasm/CLAUDE.md) §The npm Facade). The policy is fixed: one
buffer per module instance — so per isolate, each worker holding its own — shared by the three
languages and allocated after the first parse; it grows to the next power of two at least the
largest tape seen, from `TAPE_BUFFER_MIN_BYTES`, never past `TAPE_BUFFER_CAP_BYTES` (a tape past
the cap is copied fresh every call), and never shrinks (§Threading & host residency). The
bench's N-API rows wrap the raw exports the same way (`benches/js/lib/napi.ts`), so they time
what ships; `scripts/test_napi_npm.ts` pins the raw export's fit / no-fit / failure contract and
that a result reads the same after later calls have reused the buffer.

The locations helpers (`reconstruct_locations` / `create_locator`)
ship here too: `tsv_wasm/npm/locations.js` is pure JS over the span-only wire, over the
internal `locations_core.js` it shares with the decoder's loc mode (which builds
`{locations: true}`'s `loc`) — so the staging script copies those same files in and the
loader's `parse.js` re-exports the helper whole (`export *`), so the names are
never listed a second time. It is also the loader's `./locations` subpath, as in the wasm
packages that parse: pure JS importing nothing but its sibling core, so it loads no addon —
`scripts/test_napi_npm.ts` imports it from the staging that has no platform package, where
the loader itself throws. The `IgnoreStack` discovery class ships too — a `#[napi]` twin of
`tsv_wasm`'s wrapper over the same `tsv_ignore` / `tsv_discover` pair, re-exported
straight off the addon since it takes no options bag.

**The `tsv` bin here IS the native CLI** (the esbuild/biome npm shape): the
loader's bin is `npm/bin.cjs`, a dispatcher that resolves the platform
package's `tsv`/`tsv.exe` — the real `tsv_cli` binary shipped beside the
addon, whose release it does not check against the loader's (no decoder rides with
it) — and execs it, forwarding argv (as Node decodes it: a non-UTF-8
argument arrives U+FFFD-spelled, so the binary's `Invalid utf8` refusal is
unreachable here — [docs/cli.md §Multi-File Formatting](../../docs/cli.md#multi-file-formatting)),
stdio, exit codes, and signals. So `npx tsv format src` on this package gets the native CLI's exact
contract: real `--jobs` parallelism, parallel discovery, native error paths.
The dispatch never loads the addon (it resolves the package and probes the
file, a negligible cost) and never reads PATH — only this package's own
optionalDependency. End to end the bin is the raw binary plus a fixed overhead:
Node's startup, then the dispatcher's own `node:` requires, resolve, and exec or spawn.
Where a failed `process.execve` throws (Node ≥ 26.1, Bun; never Windows) the binary replaces
the Node process, so a signal to its pid reaches the CLI; an earlier Node aborts on that
failure, which would lose the `cli.js` fallback below, so there and on Windows the binary runs
as a child — one a signal to the dispatcher alone leaves running. When no binary is reachable, `bin.cjs`
defers to `cli.js` — `tsv_wasm/npm/cli.js`, the shared JS mirror of the same
contract, copied in at stage time; it imports its engine from `./index.js`,
so the copy binds to the native loader with no adapter. Its `--jobs` is real
too — path mode fans onto `node:worker_threads` above a file-count threshold
(`NATIVE_WORKER_FILE_THRESHOLD`, its own: the mirror sizes the pool per engine,
and this one has no wasm tier-up competing for cores, so it both crosses over
sooner and scales to the full physical core count where the WASM copy peaks at
half) —
but the workers here load the addon themselves, since this package exports no
compiled `wasm_module` for them to inherit (the WASM package does, and its
workers take it through the `./worker` entry). That path is the only place the
pool runs over the native engine — and over this engine the mirror never formats a
path on the main thread at all (a `--jobs 1` is a pool of one worker, since a native
overflow there is the `SIGSEGV` below) — and `scripts/test_napi_npm.ts` covers it
against a one-worker run. The dispatcher lives in a
napi-only file rather than as a branch inside the shared `cli.js` so the wasm
copy stays byte-identical with no dead dispatch code — and so the wasm CLI
can never resolve a sibling-installed native platform package by accident.

Tests: `npm run test:napi:npm` stages a temp `node_modules` and drives the
packaged shape under Node (its `:run` then chains `npm run test:bun -- napi`,
the parse-failure table under Bun):

- **Loader resolution by BARE SPECIFIER** — the ESM walk of the `exports` map from a cwd
  inside the staging and the CommonJS `require.resolve` walk of the same map, plus the
  encapsulation (a file the map does not name stays unreachable).
- **The surface** — the options surface with exact error strings; the root and `./parse`
  each carrying exactly its family; a platform package from another release refused at load from
  either entry, naming both versions (the loader's `version.js` restaged at another version — the
  addon's is compiled in), and a matched pair's addon reporting the packages' version; the hand-written `index.d.ts` / `parse.d.ts`
  re-exporting exactly the option and error types the facade's declarations declare
  (`facade_type_names`), the parse types from `parse.d.ts` alone; the raw
  `parse_tape_<lang>` handing over aligned words the facade decodes to the JSON tree; the
  export-set diff against `@fuzdev/tsv-wasm`, entry by entry, when that package is staged
  and fresh; the unsupported-platform error.
- **package.json coherence** — pins, selection fields, `files` on both packages, the
  executable bit on the CLI binary, `addon.js`'s `SUPPORTED` vs optionalDependencies.
- **The `tsv` bin** — `bin.cjs` really dispatches to the binary (a read error in Rust's
  words, a discriminator the JS mirror never prints); it forwards exit codes, stdout/stderr and
  stdin; `--version` through the bin matches the staged package version (a binary↔package
  lockstep gate — a stale binary staged into a fresh package fails it); and `npm pack`
  ships the binary in the tarball, executable where a mode exists (the package.json check
  covers the `files` declaration and the file on disk, this covers what npm actually packs).
- **Degraded paths** — binary removed → `cli.js`; present-but-unrunnable → warn + `cli.js`;
  child killed by a signal → re-raised (SIGTERM), or reported as 128 + its number where a
  re-raise would not end the dispatcher (SIGUSR1, which would start Node's inspector
  instead) — each with `process.execve` as the runtime has it and with it removed, so a Node
  that execs still drives the spawn path. These are posix-only by nature: the fallback branch keys on any spawn
  error, so a Windows staging would re-enter an already-proven branch, and signal death has
  no Windows analogue.

The loader's declarations are graded by `npm run typecheck:packages -- napi` (also part of
a bare `typecheck:packages` run while the loader is staged): the staged package installed
into a temp consumer, its root, `./parse`, `./locations` and README examples compiled on `es2022`
alone — no DOM lib, which pins that it declares none — under `nodenext` and `bundler`
resolution. `scripts/publish.ts` Step 6 runs it: staging the loader is a file copy
(`scripts/roots/build_napi_packages.ts --loader-only`, no cargo build), so the WASM release stages it at
the release version and grades it beside the three wasm packages. It needs the `benches/js`
TypeScript, so neither `test:napi:npm` nor the release workflow runs it
([docs/audits.md §Package-Declaration Check](../../docs/audits.md#package-declaration-check-typecheckpackages)).

Both CLIs exist here and only here, so this is also where their contract is
held together, in claims the hand-written mirror can drift on and
nothing else can see. Every one reads the native side from the platform
package's **binary directly**, never through `bin.cjs`: the dispatcher falls
back to `cli.js` when the binary is missing or unrunnable, and a parity suite
reading "native" through it would compare the mirror to itself and pass every
row while measuring nothing. A faithful mirror cannot notice that, so an
anchor test pins it — both bins print the same help (one source,
`crates/tsv_cli/help/`), so the probe is a read error each runtime words its own
way (Rust's `(os error 2)`, Node's `ENOENT`), which separates the two bins in both
directions and fails the section if either runner is ever repointed.

- **Flag sets** — each side is handed every flag the other advertises and must
  not answer with its unknown-flag error. Recognition, not behavior: semantics
  stay with `scripts/test_npm.ts` and `tests/cli_tests/`.
- **Message precedence** — each command validates in a fixed order, so a
  doubly-bad invocation has one right answer. A table of usage errors (each
  landing before any file is touched, several of them faulty two or three ways
  at once) must produce the same exit code AND byte-identical stderr from both
  bins — argh's own parse failures included, since `cli.js` transcribes argh's
  grammar and its words (`parse_argv`). Where the messages stop being either's
  — the OS words its own `ENOENT` — the table stops; those agree on the exit
  code alone.
- **The `--jobs` accepted set** — a Rust `usize` on one side, its transcription
  (`usize_from_str`) on the other, so the verdict is pinned over both edges
  (`+5`, `usize::MAX`, one past it).
- **Invalid UTF-8** — the native CLI reads with Rust's `read_to_string`, which
  refuses invalid bytes; Node's `readFileSync(path, 'utf-8')` substitutes
  U+FFFD and returns a string that looks fine, so `cli.js` decodes strictly
  instead. The format path is why it matters: a stray byte inside a string
  literal still parses after substitution, so the lossy read wrote the repaired
  text back over the author's file and reported success. The row asserts the
  refusal AND that neither bin touched a byte.
- **Repeated options** — argh refuses a second `--content`/`--parser`/
  `--source-type`/`--jobs`, and so does `cli.js`, which parses by argh's
  grammar. The sharp one is `--parser ts --parser css`, which
  unrefused does not merely pick a value but formats the input under a grammar
  the same invocation named against. Repeated switches are the control: argh
  counts them, so neither bin may refuse those.

The **libc detection** is pinned here too, and not against this host: `is_musl`
takes its three probes as a bag, so the suite drives the verdict over the hosts
no runner has — Alpine, a glibc box with musl installed, a runtime whose
`process.report` is missing or partial — and asserts which probes a verdict
paid for, since the ordering is what keeps the common case one readdir. The shared
`tests/discovery/scenarios.json` parity table runs through **both** bin
entries: `bin.cjs` (native discovery via the shim — the real `npx tsv` path)
and `cli.js` directly (the fallback JS loop over the native `IgnoreStack`,
the table's standing third consumer beside `scripts/test_npm.ts`'s wasm CLI
run and the native `tests/discovery_parity.rs`). Runs per OS in CI (the
`platforms` job on macOS + Windows, the `artifacts` job on Linux).

### Release

The set publishes **only** through `.github/workflows/release.yml`, as every npm package
does (`scripts/publish.ts` bumps, gates and tags, and publishes nothing); the WASM side
is the root [CLAUDE.md §Publishing](../../CLAUDE.md#publishing).

- **Triggers.** The v\* tag `scripts/publish.ts` pushes; `workflow_dispatch`, a dry-run
  rehearsal by default whose `dry_run=false` is the recovery path for a failed tag run —
  dispatched **on the tag**, since the tag↔version assertion and the `release` job key on
  the ref (a `dry_run=false` dispatch off a branch is refused before any target builds, so
  a branch dispatch can only rehearse); and a weekly cron that builds and gates the whole
  matrix as a forced dry-run, so a container/runner breakage surfaces within a week.
- **Per target**: container-pinned builds of **both** shipped binaries — the addon (`napi`
  profile) and the `tsv_cli` binary (`release`: abort + LTO; a standalone process owns its
  own crash, so the addon's unwind rationale doesn't apply) — both **profile-guided**, by
  the steps of `scripts/pgo/pgo.ts` (`npm run build:pgo` runs them all locally): the
  `../corpora` snapshot is shallow-fetched at the commit `GATE_CHECKOUT_IDS` records and
  refused unless its `collections/` tree is the pinned one; the instrumented pair
  (`scripts/pgo/build.sh`, the one spelling of the PGO RUSTFLAGS) trains **on the target**,
  each binary as itself over the snapshot's `origin: own` collections (the manifest read
  from the pinned commit) as authored, over every surface it ships — the CLI directly, the
  addon through the loader's `cli.js` and, for the strip, the import records and the tape
  route, in process; `parse` on every file (the CLI's wire-JSON path, also with
  `--locations`; the addon's `cli.js parse` decodes the tape route), the type strip on every
  TypeScript file, the import records on every TypeScript and Svelte file and the tape route
  (`parse_<lang>` from `./parse`: the writers' tape copies and the decode) on every file (the
  addon's alone), then `format --jobs 1` — on the host for the gnu rows (their 2.28-floor binaries
  run there), in node:alpine for musl. `--jobs 1` fixes WHAT runs, not the profile's bytes: address-keyed
  and per-process-seeded hash tables count differently run to run, so two trainings write
  different profiles and the binaries' bytes differ. That is the contract: the
  OUTPUT is gated byte-identical to a plain build's; the profile and the binary's bytes are
  not reproducible, and nothing grades them.
  The toolchain's own `llvm-profdata` merges it (refused unless its LLVM is the
  instrumenting rustc's, which on a container row is the container's), and a merged
  profile fails unless it counts function entries (the instrumented builds pass
  `-pgo-instrument-entry`) and every hot function — the renderer, every parse entry, the
  strip, the import records, each language's tape-copy root and the sink's finish — was
  entered once for every input of its class it trained on, and once per tape leg on the tape
  route, which the addon runs twice per file (`cli.js parse` and the in-process leg) and the
  FFI library once (a CLI run that exits non-zero leaves through `std::process::exit`,
  which on Windows writes no profile, so there the strip's floor leaves out the refused
  strips). The use builds turn LLVM's cost-benefit inliner off
  (`-inline-enable-cost-benefit-analysis=false`), the size lever, and its ext-TSP block
  placement on (`-enable-ext-tsp-block-placement`). Then the PGO gates:
  `-Cprofile-use` on every workspace crate's rustc command line (`tsv_binding`, the
  bindings' shared substrate — its format path and parked tape sink — among the addon's),
  and no profile diagnostic in the use builds' logs but the build scripts' and those for
  dead code (a hash mismatch, or a missing function the instrumented binary's own
  profile records in the module diagnosed, is a stale profile, silently no PGO; a missing
  function is dead code only on Mach-O and COFF, whose links drop a dead function's records,
  and only when the instrumented binary records nothing of it in the module the diagnostic
  names (a local function's record is per codegen unit, so one module's dead copy can sit
  beside another's live one), and every diagnosed module of a crate the instrumented records
  name carries a CGU hash they give it (a use build from another crate world, which no
  per-module record matches, fails rather than reading as all dead code); registry crates
  compile with `--cap-lints allow`, which silences theirs, and are source-pinned by
  `Cargo.lock`); instrumentation sections in the trained binaries and none in the shipped
  ones; the PGO CLI and addon byte-identical to the plain `release` CLI over the whole
  snapshot and every fixture (format) and over the fixture inputs plus a stride of the
  snapshot (parse, `parse --locations`, strip — the addon's tape route held to the plain
  CLI's wire read back through `JSON.parse`, key order included, with the regex and BigInt literal
  values spelled back as the wire spells them), and the PGO addon's import
  records equal to the instrumented addon's (the CLI has none); and the depth limits' stack contract in the
  staged addon itself (`scripts/pgo/addon_depth.ts`: every shape at its accepted depth on a
  `worker_threads` worker sized to the contract less its margin, after a control pass on a
  far smaller thread has overflowed — the setting is a live limit — and, on Windows, where
  libuv's worker stack size is the thread's commit rather than its reserve, run under a
  scratch copy of node.exe per pass whose PE stack reserve sits just above that pass's
  request, so each thread is that reserve, and the gate keeps nearly the tenth margin of
  every other row; where that still cannot grade — a copy does not start, the gate's
  thread would exceed the contract, or the control survives on a thread the reserve rather
  than its request sized — `win32-x64`'s PGO addon depth is graded by the plain-profile
  `test:depth:napi` run instead, logged as a fallback and a workflow warning, and any other
  surviving control fails; either pass still running at its bound, `PASS_TIMEOUT_MS`, is
  killed and fails as hung, never a fallback). Every PGO build goes to `.pgo/`, outside the
  `target/` every row caches, so no profile-use build is ever restored from a cache. The bench's native rows measure the same
  pipeline's output: `npm run build:bench:pgo` runs it locally (`pgo.ts all --ffi`, with
  the bench's C-FFI library as a third world) and stages the gated pair in `.pgo/bench/`.
  The gnu rows build in almalinux:8 → glibc 2.28 floor (Node's own binary floor), measured
  by the workflow's floor gate over both artifacts; musl in rust:alpine with `-crt-static`
  off, both gated GLIBC-free. Then per-artifact size bounds (`scripts/roots/validate_napi_artifact.ts --triple <t> --pgo`, the entry behind `npm run validate:napi`;
  one tight anchored band per binary, a PGO set for what ships and a plain set graded on
  every PR over the Linux host build by `check.yml`'s `artifacts` job) and the npm-shape
  test over the real artifacts (node:alpine for musl).
- **Publish job**: gathers all six and the `wasm` job's three WASM packages, stages the
  loader (`--loader-only`), and runs
  `scripts/publish_npm.ts` (from `scripts/roots/publish_npm.ts`, on Node's own modules: the
  job can publish to npm, so it installs nothing,
  [docs/tasks.md §`publish:npm`](../../docs/tasks.md#publishnpm)) — completeness (addon + CLI binary per platform) and
  version-lockstep checks, re-arming the CLI binaries' executable bit (artifact transport
  drops file modes — without it every posix `npx tsv` would EACCES), the WASM packages
  then platforms-then-loader order, idempotent skip-if-published. It is a **dry run unless `--wetrun`** (which the job
  passes only on a real publish): a dry run skips nothing and runs
  `npm publish --dry-run` over every package, reading npm's already-published refusal as a
  pass, so the dispatch and cron rehearsals really pack the set between releases. Locally,
  `npm run publish:npm` proves staging + the refusal logic, then **stops at
  the partial-set refusal by design** — local staging holds only the host platform; the
  full-set rehearsal is the `workflow_dispatch` dry run.
- **Auth**: npm trusted publishing (OIDC) — every package the job publishes (the seven here and
  the three WASM packages) names `.github/workflows/release.yml` as its Trusted Publisher on
  npmjs.com, and the publish job's `id-token: write` is exchanged for a short-lived publish
  credential. No npm token exists, and each package refuses publishing by token. A new
  package needs its Trusted Publisher configured after a first publish by hand, since
  trusted publishing is configurable only on a package that exists.
- **Approval**: on a real publish the three jobs holding a credential (`publish`, `release`,
  `publish_crates`) run in the GitHub environment `release`, each waiting for the maintainer's
  approval; a rehearsal takes no environment. The protection is repo and registry settings, not
  the workflow's (its header comment lists them).
- **GitHub Release** (the `release` job, after a real publish only — the tag push or a
  `dry_run=false` dispatch on the tag, never the cron or a dry run). Body: `CHANGELOG.md`'s
  stamped `## <version>` section (`scripts/release_notes.ts`; preview with
  `npm run release:notes -- v<version>`). Assets: each platform package's native `tsv`
  binary (`tsv-<triple>`, `tsv-win32-x64.exe`) + a `SHA512SUMS` (`sha512sum -c`), pulled
  back **from the registry** (`scripts/release_assets.ts`; `npm run release:assets -- v<version> --out <dir>`),
  so an asset is byte-identical to what npm serves even on a recovery re-run where the
  matrix rebuilds while the publish step skips live versions; its registry reads retry for
  a bounded window, since a just-published version can lag the read path. Beside them, the
  binaries' third-party `NOTICE` (the WHATWG entity table's license, copied from the
  checkout; every package ships the same file — `THIRD_PARTY_NOTICE` in
  `scripts/npm_metadata.ts`). Every asset, the checksum file included, gets a Sigstore build provenance attestation
  (`actions/attest-build-provenance`, ahead of the Release so a failed attestation fails
  before anything is public; `gh attestation verify <file> -R fuzdev/tsv`). The first create
  attaches the assets in the same call, so a Release is never public without them; on a
  re-run an existing Release keeps its notes, the assets re-upload with `--clobber`, and
  the attestation is made again. A re-run, like a `dry_run=false` dispatch on the tag, runs
  the tag's own workflow and scripts, so it recovers a fault outside the tag's tree (registry
  lag, an outage), never one in it. The job holds the workflow's only `contents: write` and
  `attestations: write`, and no npm token. The checksum file and the attestation are this
  channel's whole integrity story; it has no signed release log of its own.
- **`crates` job** (last, after `publish` and the Release, `release` skipped on a
  rehearsal): the crates.io rehearsal, `npm run publish:crates` as a **dry run on every
  trigger** — packaging + the per-crate isolated build, and the `cargo semver-checks`
  public-API gate (`--expect-tag` on a tag ref). Not part of the N-API set: on a real publish
  the `publish_crates` job then publishes them by crates.io trusted publishing
  (`publish:crates:ci`; root [CLAUDE.md §Publishing](../../CLAUDE.md#publishing)).
  It follows the Release because tsv_cli's binstall metadata points at its assets
  (`release_asset_name` in `scripts/napi_host.ts` spells both; `package:audit` grades the
  table against this workflow's matrix).

## Marshalling & errors

napi-rs marshals the JS string into a Rust `String` and the returned `String` back out — **no raw pointers, no manual free** (unlike `tsv_ffi`). An engine failure with no point — an argument refusal, the size cap — is returned as `napi::Result::Err(napi::Error)`, which napi-rs converts to a **thrown JS error**; there is no status out-param to read (the FFI shape).

**A failure the source causes is RETURNED, not thrown.** Each export is two halves:

- **The engine work**, in a per-language module (`svelte_engine` / `typescript_engine` /
  `css_engine`, generated by `lang_bindings!`), returning a crate-private `Failure` —
  `Plain(message)` for an argument refusal or the size cap, and `Returned { kind, construct,
  report }` for a pointed one: `kind` `'parse'` (a syntax error), `'too_deep'` (a source past
  the depth limits) or `'refused'` (a format's refusal of a source that parses, or a strip
  refusal, with its `construct`) — named from the report's `ErrorKind` by
  `tsv_binding::failure_kind`, the table `tsv_wasm` names it from too — over the `ErrorReport` `Error::to_report` gives — a strip refusal's own `Error` included — (the
  message, the frame, and the span as two `WirePoint`s).
- **The `#[napi]` wrapper**, which takes the `Env` napi-rs injects (`&Env`, not a JS argument,
  so the arity is unchanged) and returns `Either<String, Object>` (`Either<Undefined, Object>`
  for `parse_internal_*` under `bench`, `Either<Unknown, Object>` for `parse_tape_*`): the product as before, or the `{ok: false, error}` object
  `failure_result` builds — `error` with `kind`, `construct` (a strip refusal's alone),
  `message`, `frame`, `start`, `end` and `loc: {start: {line, column}, end: {line, column}}`, set
  in the order `tsv_wasm`'s setters run, so the two engines' objects read alike. No `Error` is
  built and nothing is thrown, so napi-rs's `Either::A` string path is the success path
  unchanged. Were building that object to fail, the failure is thrown as a plain error carrying
  its message and frame instead (`Failure::into_napi`). A `Plain` is thrown as an `Error`
  built on `env` (`plain_error`), its own enumerable `code: 'GenericFailure'` deleted — a plain error passes through the facade as the
  same object, and a package swap must not change what a caller's `Object.keys` reads.

The npm facade's `read_failure` (`crates/tsv_wasm/npm/api.js`) checks that object — the contract `tsv_wasm`'s hand-declared `Object` binding meets too — and hands back a copy built in its own realm: this object belongs to the host's main realm, which a `node:vm` caller or a vitest vm pool does not share (a thrown `plain_error` or panic stays the addon's). The split exists because the in-crate tests cannot construct an `Env`: they drive the engine halves and assert the `Failure` directly; `scripts/test_napi.ts` asserts the returned object across the real boundary under Node; `npm run test:bun -- napi` runs the parse-failure table over the staged loader under Bun — a local gate only, chained by `test:napi:npm[:run]` on a machine with bun; no publish runs it. A format's parse reads the CR-folded text, so its engine half (`tsv_binding`'s `parse_format!`) parses through the language's `parse_folded` (`FoldedSource::parse_with`), which maps the error back onto the caller's source before its span is taken; `format_svelte`'s refusal of a lone CR inside an in-tag `//` comment (`tsv_svelte::__private::parse_folded`) is an `Error::refusal` — no syntax error, spanning the CR — so it travels as `kind: 'refused'`.

**Panic contract:** a Rust panic — always a tsv bug — surfaces as a **thrown JS error**, never a host abort: an `Error` whose message is `panic: <payload>` (`panic: <unknown>` for a payload that is neither a `&str` nor a `String`), the text the C FFI reports, from the one helper both bindings call (`tsv_binding::format_panic`), and whose one own key is napi-rs's `code`, `'GenericFailure'`. Two halves, both required (unwind alone enables the catch, it does not perform it): every export runs its whole body through `catch_panic` (the engine exports through `engine_export`, which also hands back a returned failure), and the addon builds with the workspace **`napi` profile** (`release` + `panic = "unwind"`; `panic` can't be set per-package, and flipping `[profile.release]` would perturb the size-bounded WASM bundles and the abort-profile FFI/CLI artifacts). Bench, `test:napi`, and publish all use the same profile, so what is measured and tested unwinds as the shipped addon does (`test:napi` loads the plain build in `target/napi/`; the bench and the published addon are also profile-guided — §Release). Every export also keeps `#[napi(catch_unwind)]`, the backstop for a panic in napi-rs's own argument and return conversions, outside `catch_panic`: it throws the bare payload (`panic from Rust code: …` for a non-string one), which the corpus tools' panic gate would not classify, so nothing of tsv's runs under it alone. After a caught panic the per-thread state stays usable — the take/park protocol of the language stores and of `tsv_binding`'s doc arena leaves each thread-local slot empty while a call runs, so unwind and abort converge on the same state. **Stack overflow is not catchable** and still aborts the host. The contract is proven end to end by `scripts/test_napi.ts` via the test-only `panic_probe` feature's `__panic_probe` export (panics inside the language stores' slot, nested in the doc arena's under `format`; the test asserts the thrown error's class, exact message, own keys and classification twice, then correct parse + format output — the take/park recovery at the real boundary) and `__panic_probe_any` (a payload that is no string). Published builds never enable the feature; the test skips when the export is absent.

## Threading & host residency

Three properties a Node/Bun host inherits from this crate, none of them visible from the export signatures:

**Every export is SYNCHRONOUS and runs on the calling thread.** There is no `AsyncTask`, no threadpool hop — a `format_svelte` call on the main thread blocks the event loop for the duration of the format. That is the right default for a formatter (the work is CPU-bound and short, and an async hop costs more than most files take), but it is a contract a host has to plan around: a server formatting large files on its request thread stalls every other connection for that span. The escape hatch is the host's, not the addon's — a `worker_threads` pool, which the next paragraph is about.

**The addon is loaded per JS context, and its doc arena and stores are per THREAD.** The doc arena (`tsv_lang::doc::arena::with_doc_arena`) and the language crates' parked stores are thread-locals, so a worker pool gets one set per worker and needs no coordination — concurrent calls across workers never share either. This is a real contract rather than an implementation note, because a single-threaded test cannot tell "per thread" from "one global": a change that made either shared would pass every in-crate test and corrupt output only under concurrency. `scripts/test_napi.ts` pins it directly — four workers `process.dlopen` the addon and loop format/parse/a returned failure, asserting each worker observed exactly ONE distinct result per operation — which also covers addon **context-awareness**, since a non-context-aware addon fails to load in a worker at all.

**⚠️ The stack the addon runs on is the HOST's thread, and the addon cannot raise it.** The parser and printer are recursive descents, and a stack overflow is not a catchable panic — the `catch_unwind` on every export turns a *panic* into a thrown JS error but can do nothing about an overflow, which is a bare `SIGSEGV` that kills the host process with no message at all (Rust's guard-page handler is installed by its runtime startup, which a cdylib loaded into Node never runs). The parsers' depth limits refuse any input whose walks would not fit a 2 MiB thread (this addon builds under the `napi` profile, held to that contract by `tests/depth_limit.rs`), so on a host main thread with the common 8 MiB `RLIMIT_STACK` and on a `worker_threads` worker at Node's 4 MiB `stackSizeMb` default every accepted input runs — measured with each limit shape's deepest input through the package API; a too-deep input is a returned failure, `kind: 'too_deep'`. A host that runs the addon on a thread smaller than 2 MiB is below the contract. The native CLI in each platform package states its own reservation (`tsv_cli`'s `cli/stack.rs`), and so does the shared `cli.js` mirror in path mode, which over this engine formats every path on a pool worker reserving that same stack, never on the main thread; its single-input mode (`--content`/`--stdin`, `parse`) is the one route left on the host thread ([docs/cli.md §Recursion Depth](../../docs/cli.md#recursion-depth)).

**⚠️ The stores and the doc arena retain their high-water mark for the life of the thread, by design.** A language's parked stores keep every store's capacity across their reset (and the type strip's per-thread edit list keeps its own across a park) and `DocArena::reset` keeps its buffers' capacity outright, so both only rewind — that reuse is the whole point (see §Architecture Position) and it is why the bindings are fast in a per-file loop. The cost is that one pathologically large file permanently sets that thread's floor: a long-lived host that formats a 10 MB file once holds that capacity until the thread exits. There is no `trim`/`shrink` export, and that is a decision rather than a gap: the per-file loop the retained capacity serves is the loop a trim would be paid from. The release valve is the thread itself — format outsized inputs on a worker the host then retires, and that thread's stores, doc arena and edit list go with it. The parse family keeps two more buffers, the same way: the thread's parked tape sink (the words the writer lays the tape into, `tsv_binding::tape::with_tape_sink`, uncapped like the stores) and, on the JS side of the boundary, the loader's reused tape buffer (§The npm packages) — one per isolate, grown by powers of two to the largest tape seen and kept, never past `TAPE_BUFFER_CAP_BYTES`. A worker the host retires takes both with it.


## Files

- `src/lib.rs` — All bindings: the `lang_bindings!` macro (its engine halves the shared `tsv_binding` macros — `parse_tape!` / `parse_internal!` (under `bench`) for the parse exports, `parse_format!` carrying the format path's unset source type — with `napi_source_type` decoding the optional `sourceType` string per `tsv_binding::Family`), the three `lang_bindings!` invocations, the `strip`-gated `strip_typescript` export (its engine half `strip_typescript_engine`), the `imports`-gated `parse_imports_typescript` / `parse_imports_svelte` exports (their engine halves beside them, each `tsv_binding`'s `parse_imports_json!`), the ungated `addon_version` export, the `format`-gated `IgnoreStack` class, `catch_panic` and `engine_export` (every export's body runs through one of them), the `panic_probe` exports, and a `#[cfg(test)]` module. The panic probe panics inside `tsv_ts::__private::with_stores`, and inside the doc arena's slot under `format`; the strip runs over the per-thread stores (`tsv_ts::__private::with_stores`), and the format export reaches the doc arena through the macros. What every export family shares (the source-type decoder, `Failure`'s parse arm, the failure object) is gated on the private `_internal_exports` feature, which each family enables, rather than on an `any` over the families
- `npm/` — the `@fuzdev/tsv` loader package source (`index.js` + `index.d.ts`, the root, and `parse.js` + `parse.d.ts`, the `./parse` entry, over `addon.js`, which imports the `version.js` staging writes, and `tape_buffer.js`, the reused tape buffer `parse.js` hands the addon — hand-written: the loader plus the wasm packages' own facade over the addon, so the surface is theirs minus the WASM lifecycle (§The npm packages states the exact delta, and the suite diffs it as a set), and bound by the same `.js`-extension rule on relative specifiers ([../tsv_wasm/CLAUDE.md](../tsv_wasm/CLAUDE.md) §Line/Column Reconstruction Helper), asserted by `scripts/test_napi_npm.ts` — + `platform.cjs` (triple detection) + `bin.cjs` (the `tsv` bin dispatcher) + `README.md`); staged with generated package.jsons by `scripts/build_napi_packages.ts`, which also copies in the shared facade (`api.js` / `api_parse.js` / `api_strip.js` / `api_imports.js` and the `facade_*.d.ts` declarations), the tape route (`tape_engine.js` + the generated `tape_decode.js`), the `locations.js` helper and the `cli.js` fallback (see §The npm packages)
- `build.rs` — `napi_build::setup()` (linker config for the addon)
- `Cargo.toml` — `crate-type = ["cdylib"]`; `unsafe_code = "deny"`, not `allow` — `#[napi]`'s generated items carry their own `#[allow(unsafe_code)]` (an inner `allow` overrides `deny`), so the macro output compiles while any hand-written `unsafe` stays a compile error; deps `napi` + `napi-derive` (3.x) + `tsv_binding`, plus the `format`-optional `tsv_ignore` + `tsv_discover` behind `IgnoreStack`, build-dep `napi-build` (2.x). `format` → `tsv_binding/format` + those two (the line-terminator fold `parse_format!` runs reaches `tsv_lang` through `tsv_binding`; the crate's direct `tsv_lang` edge is the panic probe's alone)

The in-crate test module drives the binding in-process — all three languages' engine halves × `parse_tape` / `format` (and `parse_internal` under `bench` — compiled by `lint`'s and `typecheck:release`'s `--all-features` builds, run by `cargo test -p tsv_napi --features bench`, which no gate runs), plus the goal axis and its two refusals (an invalid `sourceType` string; a `sourceType` handed to a goalless language) — so `cargo test` exercises the native binding without a Node host (the WASM package suites don't cover napi). The per-language `parse_tape` assertions check each export's words are its own language's wire writer's tape, which also guards the `lang_bindings!` wiring against a transposed invocation, and its failures the parse's own, graded against a test-only JSON-wire parse (`json_wire!`); the error tests assert a parse failure is a returned `Failure` whose frame's header prints its point, the same one from parse, `parse_internal` (under `bench`) and format — on a CRLF source too, whose format reports the caller's coordinates; one test exercises this crate's distinctive risk — that the per-thread stores and the doc arena (`tsv_lang::doc::arena::with_doc_arena`) `reset()` cleanly between back-to-back calls, interleaved with the language crates' free functions over the same slots; a multibyte round-trip guards the char-offset boundary; and `catch_panic` is driven directly — a `String` and a non-string payload's text, napi-rs's `GenericFailure` status, a body's own result passed through. What `cargo test` can **not** reach is the napi-rs **marshalling** layer (the `#[napi]` JS-string ↔ Rust `String` conversion, the `Env`-built error and the `napi::Error` → *thrown* JS error path) — that's covered by the bench's Node runner and by `scripts/test_napi.ts` (`npm run test:napi`), which `process.dlopen`s the built addon and asserts a format, a tape parse, that no `parse_internal_*` is compiled, a returned parse failure's object (its keys, span and `loc`), a thrown argument refusal, a multibyte round-trip, the panic contract (via the `panic_probe` feature; skipped against a probe-less artifact), and the worker-thread threading contract (§Threading & host residency) across the real JS boundary.
