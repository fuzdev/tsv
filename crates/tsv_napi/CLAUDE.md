# tsv_napi

> N-API bindings for `tsv`. Builds to a `cdylib` (`libtsv_napi.{so,dylib,dll}`) loaded by Node.js / Bun as a native addon, via [napi-rs](https://napi.rs).

## Architecture Position

Depends on `tsv_ts`, `tsv_css`, `tsv_svelte`. The **Node/Bun** sibling of the binding trio: [`tsv_ffi`](../tsv_ffi/) is Deno's C-FFI path (`Deno.dlopen`), [`tsv_wasm`](../tsv_wasm/) is the universal WASM path, and `tsv_napi` is the native path for the N-API runtimes. Same engine, same `lang_bindings!` shape, different binding boundary.

`npm/` is the source of the `@fuzdev/tsv` loader, and holds only what is the loader's own: the API a package user calls is the facade in `crates/tsv_wasm/npm/`, copied in at staging.

- **What an export does, which languages take a source type**: read [`tsv_binding`](../tsv_binding/CLAUDE.md), whose macros every parse, format and imports body is built from. `strip_typescript` has no macro: its body is written by hand here and in `tsv_wasm`, so change both.
- **How a call crosses into JS** — the tape copy, returned failures, the panic catch: read `src/lib.rs`'s module doc.
- **The parse wire**: read [../../docs/tape_format.md](../../docs/tape_format.md).
- **The API, its options and its error texts**: read [../tsv_wasm/CLAUDE.md](../tsv_wasm/CLAUDE.md) §The npm Facade.
- **Finding and loading the addon**: read `npm/addon.js`, and `npm/platform.cjs` for telling musl from glibc.
- **The `tsv` bin**: read `npm/bin.cjs`.
- **What a staged package holds**: read `scripts/build_napi_packages.ts` and the facade's file table, `scripts/npm_facade.ts`.
- **The release build and publish**: read [§Release](#release).
- **The build commands**: [../../CLAUDE.md §JS Bindings](../../CLAUDE.md#js-bindings).

## Exports

- **Hand-write no `unsafe`.** `unsafe_code` is `deny`, which `#[napi]`'s generated items lift for themselves, so any other `unsafe` is a compile error. This is why a tape's `into` is a `Buffer`: napi-rs lends a `Buffer`'s bytes to Rust safely, and a typed array's only through `unsafe`.
- **A tape is copied out, never lent as an external arraybuffer** over the addon's allocation: napi frees such a buffer in a finalizer, which runs only once the event loop turns, so a synchronous loop of parses would hold every tape it made until it yielded.
- **Every parse, format, strip and imports export takes the parse goal as its optional second argument** (`"script"` / `"module"`; a tape export's optional `into` comes third) — one export per (language, operation), with no goalless twin to pick between. **Svelte and CSS REJECT a set source type** rather than ignoring it.
- JS export names are kept **snake_case** via `#[napi(js_name = "…")]` (napi-rs would otherwise camelCase them) so the addon's names match `tsv_wasm`'s.
- **`IgnoreStack` is method for method `tsv_wasm`'s `#[wasm_bindgen]` twin**: add a method to both in the same edit, and declare it in `npm/index.d.ts` ([../tsv_wasm/CLAUDE.md](../tsv_wasm/CLAUDE.md) §Discovery Matcher + Policy).
- ⚠️ Its maybe-a-warning methods return **`Either<String, Undefined>`, not `Option<String>`**: napi-rs maps `None` to JS `null` where wasm-bindgen maps it to `undefined`, and a package that exists to be swapped for the other must not change which one a caller sees. The `loose_root` ARGUMENT stays `Option<String>`, whose conversion reads `null` and `undefined` alike as none — what wasm-bindgen's does — so both packages declare it `loose_root?: string | null`.

## Features

`format`, `parse`, `strip` and `imports` are the defaults, and the addon always ships all four (the split exists so the crate mirrors its siblings): **no build task produces a single-feature `tsv_napi`**, so `npm run typecheck:features` (in `check`) is what keeps each one compiling alone. No shipped build enables either of the others:

- `bench` — the `parse_internal_<lang>` exports. The bench loads the shipped addon, so no Node or Bun row times `parse_internal`; `build:napi:corpus` enables it for the conformance tools.
- `panic_probe` — the exports that drive the panic-contract test (`npm run test:napi`).

## The npm packages: `@fuzdev/tsv` + platform packages

Staged by `npm run build:napi:packages` into `crates/tsv_napi/pkg/` (gitignored): the `@fuzdev/tsv` loader, and one `@fuzdev/tsv-<triple>` platform package, which holds the addon and the real `tsv_cli` binary.

- **One triple per invocation, by design** — a machine can only have built its own triple — and never cross-compiled: each release row trains and gates the binaries it ships where they run.
- **The platform list is written twice**, `SUPPORTED` in `npm/addon.js` and `SUPPORTED_TRIPLES` in `scripts/build_napi_packages.ts`: change both. A new platform also takes a line in `npm/README.md`'s platform list, a row in the release matrix, its size bands in `scripts/validate_napi_artifact.ts`, and, unless it is musl, an entry in `tsv_cli`'s binstall table.
- **Every script the loader ships is ASCII**, comments included ([docs/audits.md §ASCII Scripts](../../docs/audits.md#ascii-scripts-testnode-validateartifacts)).
- **The loader is ESM**, the same module system as the wasm packages, which is what lets shared sources (`locations.js`, `cli.js`) load unchanged in either package. The only CommonJS is the `createRequire` shim that loads the `.node` and the bin's `bin.cjs` + `platform.cjs` (an ES-module entry would cost every run's startup).
- **`@fuzdev/tsv` is the full native distribution; `@fuzdev/tsv-wasm` is the fallback** — so parity runs the whole way: same export names, same `(source, options?)` bags, same error strings. The deliberately absent exports are the WASM lifecycle ones (`init`, `init_sync`, `wasm_module`, `reinstantiate`) and `IgnoreStack`'s `free()` / `[Symbol.dispose]`; `npm/index.js`'s header says why for each. `cli.js` tells the engines apart by three of them (`wasm_module`, `reinstantiate`, `free`), so adding one here changes how it runs.
- ⚠️ `scripts/test_napi_npm.ts` diffs the two packages' export sets only when the wasm package is staged and fresh, and SKIPS otherwise: `npm run test:napi:npm` does not build that package, so run `npm run build:npm:all` first when you change either surface.
- **The root entry loads no parse code and no tape decoder**: the parse family is the `./parse` entry's alone. **No entry exports `parse_tape_*` or `addon_version`**: they are plumbing between the addon and the loader.
- **The loader and the addon must come from one release**: `npm/addon.js` compares `addon_version()` with the loader's own `version.js`, which staging writes, and throws on a mismatch.
- **The loader reuses one tape buffer** (`npm/tape_buffer.js`), passed to every `parse_tape_<lang>` as its optional `into`: one per isolate, which grows by powers of two up to a cap and never shrinks. The tape it returns is a view, valid only until the next parse: whatever reads it must copy out all it keeps before returning, as the decoder does.

**The `tsv` bin here IS the native CLI**: `npm/bin.cjs` execs the platform package's `tsv_cli` binary, and falls back to `cli.js`, the JS mirror shared with `@fuzdev/tsv-wasm`, when it can't.

- It never loads the addon and never reads PATH — only this package's own optionalDependency. It does not check the binary's release against the loader's: that check protects the facade and its tape decoder, and the binary uses neither.
- **The dispatcher stays in this napi-only file, never a branch inside the shared `cli.js`**, so the wasm copy stays byte-identical with no dead dispatch code — and so the wasm CLI can never resolve a sibling-installed native platform package by accident.
- **Call `process.execve` only where a failed one throws** (`execve_throws`): an earlier Node aborts on that failure, which would lose the `cli.js` fallback. Everywhere else the binary runs as a child.

### Release

The set publishes **only** through `.github/workflows/release.yml`, as every npm package does (`scripts/publish.ts` bumps, gates and tags, and publishes nothing); the WASM side is the root [CLAUDE.md §Publishing](../../CLAUDE.md#publishing). For the matrix, the auth and the approvals, read the workflow's header comment; for each step and gate of the profile-guided build, `scripts/pgo/pgo.ts`'s module doc; for the publish, `scripts/publish_npm.ts`'s module doc.

- **Triggers.** The v\* tag `scripts/publish.ts` pushes; `workflow_dispatch`, a dry-run rehearsal by default whose `dry_run=false` is the recovery path for a failed tag run — dispatched **on the tag** (a `dry_run=false` dispatch off a branch is refused before any target builds, so a branch dispatch can only rehearse); and a weekly cron that builds and gates the whole matrix as a forced dry-run.
- **Order**: the WASM packages, then the platform packages, the loader last, so it never goes live before the binaries it resolves. A partial set never publishes.
- **Locally, `npm run publish:npm` stops at the partial-set refusal by design** — local staging holds only the host platform; the full-set rehearsal is the `workflow_dispatch` dry run.
- **What PGO promises is the output**, gated byte-identical to a plain build's. The profile must be non-empty and applied, and the binaries sit in their size bands, but neither's bytes are reproducible, so no gate compares them between builds.
- **The publish job installs nothing**, since it can publish to npm: the scripts it runs import only `node:*` and relative modules ([docs/tasks.md §`publish:npm`](../../docs/tasks.md#publishnpm)).
- **Auth**: npm trusted publishing (OIDC). No npm token exists, and each package refuses publishing by token. A new package needs its Trusted Publisher configured after a first publish by hand, since trusted publishing is configurable only on a package that exists.
- **Approval**: on a real publish the three jobs holding a credential (`publish`, `release`, `publish_crates`) run in the GitHub environment `release`, each waiting for the maintainer's approval; a rehearsal takes no environment. The protection is repo and registry settings, not the workflow's (its header comment lists them).
- **A re-run is safe**: it skips the versions already live, and an existing GitHub Release keeps its notes and gets its assets again. A re-run, like a `dry_run=false` dispatch on the tag, runs the tag's own workflow and scripts, so it recovers a fault outside the tag's tree (registry lag, an outage), never one in it.

## Marshalling & errors

- **A failure the source causes is RETURNED, not thrown**, as `{ok: false, error}` in the product's place. Only an argument refusal, the size cap, a tape the sink refuses and a caught panic throw.
- **The two engines' errors must read alike**, since a package swap must not change what a caller sees: `failure_result` sets its keys in the order `tsv_wasm`'s setters run, a returned `kind` comes from `tsv_binding::failure_kind`, and `plain_error` deletes the `code` napi-rs adds, so a thrown refusal has no own keys.
- **The engine half of an export takes no `Env`**, because the in-crate tests cannot construct one: they drive the engine halves and assert the `Failure` directly. Build the JS value in the `#[napi]` wrapper.

**Panic contract:** a Rust panic — always a tsv bug — surfaces as a **thrown JS error**, never a host abort: an `Error` whose message is `panic: <payload>`. Two halves, both required:

- Every export runs its whole body through `catch_panic` (the engine exports through `engine_export`). `#[napi(catch_unwind)]` stays on each one too, as the backstop for a panic in napi-rs's own conversions, but it throws the bare payload, which the corpus tools' panic gate would not classify, so nothing of tsv's runs under it alone.
- The addon builds with the workspace **`napi` profile** (`release` + `panic = "unwind"`). `panic` can't be set per-package; never flip `[profile.release]` instead, which would perturb the size-bounded WASM bundles and the abort-profile FFI/CLI artifacts.

After a caught panic the addon stays usable, because each per-thread slot is empty while a call runs ([tsv_binding §Abort safety](../tsv_binding/CLAUDE.md#abort-safety-take-and-park)).

## Threading & host residency

What a Node/Bun host inherits from this crate, none of it visible from the export signatures:

- **Every export is SYNCHRONOUS and runs on the calling thread.** There is no `AsyncTask`, no threadpool hop: the work is CPU-bound and short, and an async hop costs more than most files take. A server formatting large files on its request thread stalls every other connection for that span; the escape hatch is the host's, a `worker_threads` pool.
- **The addon is loaded per JS context, and its doc arena and stores are per THREAD**, so a worker pool needs no coordination. A change that made either shared would pass every in-crate test and corrupt output only under concurrency; `scripts/test_napi.ts` pins it with concurrent workers, which also covers addon **context-awareness**.
- **⚠️ The stack the addon runs on is the HOST's thread, and the addon cannot raise it.** A stack overflow is not a catchable panic: it is a bare `SIGSEGV` that kills the host process with no message at all. The parsers' depth limits refuse any input whose walks would not fit a 2 MiB thread, as a returned failure, `kind: 'too_deep'`. A host that runs the addon on a thread smaller than 2 MiB is below the contract ([docs/cli.md §Recursion Depth](../../docs/cli.md#recursion-depth)).
- **⚠️ The stores and the doc arena retain their high-water mark for the life of the thread, by design**, and so do the parked tape sink and the loader's tape buffer (the last up to its cap). One pathologically large file permanently sets that thread's floor. There is no `trim`/`shrink` export, and that is a decision rather than a gap: the per-file loop the retained capacity serves is the loop a trim would be paid from. The release valve is the thread itself — format outsized inputs on a worker the host then retires.

## Tests

`npm run check` compiles this crate and runs its `cargo test`, which drives the engine halves with no Node host: nothing there crosses the JS boundary or loads the package. Run these yourself, by what you changed:

- **An export, its marshalling, the panic or threading contract**: `npm run test:napi`, over the addon alone.
- **Anything in `npm/`, the staging, or `cli.js`**: `npm run test:napi:npm`, over the staged packages. It also runs the parse-failure table under Bun, warning and skipping where there is no `bun`; no CI job has one.
- **The loader's `.d.ts` files or its README's examples**: `npm run typecheck:packages -- napi`, over the staged loader, which needs `npm run bench:install` ([docs/audits.md §Package-Declaration Check](../../docs/audits.md#package-declaration-check-typecheckpackages)).

`scripts/test_napi_npm.ts` is also where the two CLIs' contract is held together, since both exist here and only here. **A parity test there reads the native side from the platform package's binary directly, never through `bin.cjs`**: the dispatcher falls back to `cli.js` when the binary is missing or unrunnable, so the suite would compare the mirror to itself and pass every row.
