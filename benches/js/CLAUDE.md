# Benchmarking & Corpus Comparison Infrastructure

> The JS harness: benchmarks, corpus comparison vs Prettier, and the
> external-oracle conformance gates.

Uses [@fuzdev/fuz_util](https://github.com/fuzdev/fuz_util)'s benchmarking library
for statistical analysis.

**Directory note:** the **runtime-neutral** JS harness — named `js`, not `deno`, because the
same code runs under Deno, Node, and Bun ([Cross-Runtime](#cross-runtime-deno--node--bun)). The
tools that are not the bench (the comparison tools, the harvests, `diagnostics/`) are Node
entries under `roots/` (`facade_probe.ts` and `biome_heap_probe.ts` aside, which run under each
runtime they name); `smoke` is portable.

**Companion docs** — this file is the operational surface (what to run, what it
grades); the reference halves live in `docs/`:

| Doc | Covers |
| --- | --- |
| [../../docs/benchmarks.md](../../docs/benchmarks.md) | Fairness caveats, the implementation catalog, binary sizes, the dependency + canonical-oracle-pin ritual |
| [../../docs/gate_counts.md](../../docs/gate_counts.md) | The pinned counts every graded gate and harvest enforces |
| [../../docs/audits.md](../../docs/audits.md) | The standing audit gates (what each proves, blind spots, where it gates) |
| [../../docs/divergence_detector.md](../../docs/divergence_detector.md) | Divergence-pattern detection internals |
| [../../docs/workflow_corpus.md](../../docs/workflow_corpus.md) | The corpus-driven conformance workflow (triage → fixture → fix) |

## Gate map

> Which check runs which corpus/oracle, and when. `npm run check` needs only this repo (no Deno) — its
> two sibling-checkout legs (`roundtrip:audit:prettier`, `discovery:audit`) widen onto
> `../prettier` / `../corpora` when present and loud-skip when not, so a bare clone passes. Every
> other gate *requires* sibling checkouts (`../corpora`, `../svelte`, `../acorn-typescript`,
> `../typescript`, `../prettier`, `../prettier-plugin-svelte`, `../test262`, `../wpt`), so they run at dev/release cadence and
> CI runs only the committed-tree tier.

| Gate | Composition | Corpus / oracle | Cadence |
| --- | --- | --- | --- |
| **`npm run check`** | `cargo fmt --check` · `check:ast-schema` · `format:audit` · `pins:audit` · `docs:audit` · `docs:audit:docsrs` · `deps:audit` · `package:audit` · `typecheck` · `typecheck:features` · `typecheck:wasm32` · `typecheck:release` · `typecheck:scripts` · `typecheck:bench-core` · `conformance:audit` · `conformance:audit:compiler` · `variants:audit` · `schema:audit` · `scan:audit` · `fanout:audit` · `roundtrip:audit` · `roundtrip:audit:prettier` · `discovery:audit` · `canonicalize:audit` · `binding:audit` · `authoring:audit` · `paren:audit` · `razor:audit` · `fuzz:audit` (+ `:css` · `:ts`) · `fuzz:audit:debug` · `test:node` · `cargo test` (incl. fixtures) · `test:depth` · `test:audits` · `swallow:audit` · `comments:audit` · `gaps:audit` · `blanks:audit` · `fabrication:audit` · `census:audit` · `width:audit` · `ignore:audit` · `check:ast-types` · `check:loc` · `check:tape` · `clippy` | **this repo only**, save the two opportunistic legs: `roundtrip:audit:prettier` (the pinned `../prettier` format suites) and `discovery:audit` (`tsv format --list` over the `../corpora` snapshot vs its committed file list). Its one external oracle is the sidecar's install from its committed lock (`crates/tsv_debug/sidecar`): `cargo test`'s fixture leg (`tests/fixtures_tests.rs`) grades `tests/fixtures` against it LIVE (as do a few standalone regressions, `tests/prettier_idempotency_bugs.rs` and the `tests/css_*` sidecar tests) — the canonical parsers' trees, prettier's output, Svelte's compiler for render equivalence; every other fixture tree (`fixtures_compile`, `fixtures_strip`, `fixtures_imports`) and every audit grades tsv against committed files alone | every commit; the CI `check` job, which installs no Deno (cargo test's one Deno test skips there, printing SKIPPED) |
| **`npm run conformance:all`** | `pins:audit:checkouts` + `bench:pins:suites` + `compile:fixtures:validate` preflights (then `bench:harvest:svelte-styles`, late, beside the corpus legs that read its cache, `strip:corpus:run`, the type strip vs ts-blank-space over the snapshot's TypeScript, `imports:corpus:run`, the import records vs oxc-parser's module record over its JS/TS and Svelte, and `tape:corpus:run`, the binary parse wire's producers and decoder over all three languages), then `conformance` (one Node process, its N-API legs: `svelte-fixtures` · `ts-fixtures` · `ts-repo` · `corpus:compare:parse --all` · `corpus:compare:parse tests/fixtures --fixtures` · `corpus:compare:format --all`, plus `render:audit` as its one subprocess leg) **+** `conformance:test262` (pure Rust) | `../corpora` (the real-code snapshot), `../svelte`, `../acorn-typescript`, `../typescript` (tsc baselines), `../prettier`, `../prettier-plugin-svelte`, `../test262`; the **`gates`** corpus view | release; `scripts/publish.ts` **Step 3b** |
| **`npm run bench` / `bench:conformance`** | perf throughput ×3 runtimes + compose; parse-coverage report | **`perf`** view (100%-coverage invariant) / **`conformance`** view (fixtures filtered to what their own suite calls valid + wpt/test262 harvests; coverage-only + node-only) | dev / release cadence; feeds tsv.fuz.dev |
| **`npm run idempotency:sweep`** | `tsv_debug fuzz --iterations 0` over the corpus dirs — F1 (`format(format(x)) == format(x)`) + no-panic + structural reparse on every file **as authored**, plus the `locations` wire (no panic), the type strip of every TypeScript-family file (no panic, position contract, idempotence), and every wire writer's direct tape (each printed back to its wire) | **`robustness`** view (the WHOLE `../corpora` snapshot — every collection it vendors, placed or not — + the `svelte_styles` cache + the live working trees' DIFF against the snapshot; absent dirs skipped with a warning) | after a printer change; conformance cadence |
| **`npm run audit:corpus`** | the pure-Rust content-loss / robustness suite over **real code**: `roundtrip_audit --gate` · `comment_audit` · `swallow_audit` · `binding_audit --gate` (real code gating; prettier suites report-only) · `authoring_audit` · `paren_audit` (both real-code-only) · `census_audit` · `fabrication_audit` (both strict-zero off their default corpus) · `fuzz --iterations 0`. `width_audit` is NOT a leg — it has no zero to grade (../../docs/audits.md §The Corpus Bundle) | **`robustness`** view (the whole snapshot + the `svelte_styles` cache + the live diff) + the pinned `../prettier` format suites (absent working trees skipped; floor = the whole `../corpora` snapshot) | release; `scripts/publish.ts` **Step 3c**; conformance cadence |
| **`npm run render:audit -- <paths>`** | `render_audit --gate` — per `.svelte` file, does `tsv format` change what it RENDERS? Compares the browser-visible render key of the source vs of `format(source)`. The corpus-scale arm of the fixture **R** rules. **Needs the sidecar** (`svelte compile`), so it is deliberately not a leg of the pure-Rust `audit:corpus` — it rides `conformance` instead | standalone: any `.svelte` corpus, given explicitly. As a `conformance` leg: the WHOLE `../corpora` snapshot (every collection, placed or not — this leg pins no count, so it reads the root rather than the placed collections' entries) + the `suite` checkout, both version-pinned, so a live working tree can't move a release verdict | release (in `conformance`); standalone after a printer change |
| **Package / artifact gates** | `validate:artifacts` (wasm size bounds + NOTICE + ASCII scripts) · `test:npm[:parse\|:all]:run` · `test:napi:npm:run` · `test:bun` · `typecheck:packages` (the staged packages' declarations, as a consumer compiles them) · `engines:audit` (wasm vs native byte parity) | the STAGED npm packages (`crates/tsv_wasm/pkg/*/npm`, `crates/tsv_napi/pkg/*`), plus both fixture trees and `../corpora` for `engines:audit` | release: `scripts/publish.ts` **Step 6** (all but `test:napi:npm:run` and `engines:audit`); every commit: CI's `artifacts` job (`validate:artifacts`, the Node package suites, the napi suite, `engines:audit` — not `test:bun` or `typecheck:packages`); `release.yml` per target (the napi suite) and its `wasm` job (`validate:artifacts`, the Node package suites, `test:depth:wasm`, over the bytes it publishes) — full reference: ../../docs/audits.md |

**JS parser (test262) IS release-gated** — `conformance:test262` (`tsv_debug
test262 --gate`) gates the exact test262 **positive-parse** count
(`POSITIVE_PASSED_PIN` in the command); the negatives are the deferred
early-error frontier (reported, not gated). **Only CSS-WPT grading (`../wpt`) stays
manual** — its frontier is deferred §5.5 error-recovery, and real-CSS regressions
are already partly caught by `corpus:compare:parse` (CSS AST vs `parseCss`).

**Preflight.** `npm run doctor` checks the whole chain (runtimes, canonical pins,
checkout alignment, oracle presence, corpus entries, build artifacts) ahead of time.
Publish re-probes per step — Step 3b's posture is under [§Pre-release
aggregate](#pre-release-aggregate--conformance--conformanceall); Step 3c
(`audit:corpus`) re-probes the `../corpora` snapshot (its floor) the same way, and
the audit itself warn-skips any absent `live` working tree. CI's `check` job runs `npm run check`
alone — it has no sibling checkouts, so of the pinned counts only the committed-tree
ones (`fixtures_validate`, `swallow_audit`) execute there.

**`npm run check` cannot prove real-code robustness.** `tests/fixtures` is
format-stable by construction, so it never exercises a content-loss / panic / reflow
bug on real source. The extension-robustness bar is therefore two release-cadence
gates over real code: **Step 3b**'s `corpus:compare:format --all` SAFETY (content
loss vs prettier — needs the corpus N-API addon + prettier sidecar) and **Step 3c**'s
`audit:corpus` (the pure-Rust half: reparse-corruption, dropped/double comments,
`//` swallows, comment re-binding, boundary-whitespace + paren-authoring
independence, F1 idempotency, whole-comment conservation, blank fabrication,
no-panic). Content-loss and non-idempotency bugs have been found by these, never by `check`.

`roundtrip:audit:prettier` narrows that gap without closing it: it puts one
non-format-stable corpus inside `check`, which is enough to catch a
valid→unreparseable regression at the branch (it would have caught the `let`
statement-head paren strip), but the prettier suites are hand-written edge cases —
no app code, no real Svelte components, and only the reparse question. The
release-cadence gates above stay the bar for real-code robustness.

Corpus **views** are defined in [§Corpus](#corpus); the pinned counts are
[../../docs/gate_counts.md](../../docs/gate_counts.md).

## Cross-Runtime (Deno + Node + Bun)

The bench runs under all three from one shared codebase, because a single-runtime bench can
silently fold a runtime-specific effect into an engine number (the Deno-FFI fast-call memory
sensitivity that mismeasured the native path — [§Known Issues](#known-issues)). A per-runtime
delta on the same row is the detector.

**Design:**

- **Runtime-labeled sibling reports.** Each runtime writes its own
  `results/report.<runtime>.{json,md}` (+ a timestamped `…_<commit>.<runtime>.*` pair), same
  schema, never merged. `npm run bench:compose` (`compose_reports.ts`, run at the end of
  `bench:perf`) folds the siblings into the combined `results/report.{json,md}`, whose headline is
  the per-runtime delta on a row; tsv.fuz.dev consumes it plus `report.node.json` and
  `report.conformance.node.json` (the conformance surface's own report, outside the compose glob).
  The composer records per-source provenance (runtime, commit, timestamp, tsv version, machine —
  the JSON `sources[]` and the md header) and flags loudly (md banner + stderr + a JSON field):
  - **`mixed_vintage`** — siblings from different commits/versions. It folds whatever exists, so a
    fresh `report.deno.*` beside a stale `report.node.*` would otherwise read as a runtime effect.
  - **`conformance_vintage`** — the same question of the one report it does NOT fold,
    `report.conformance.node.json`, with a `stale` flag when it is at another commit than any perf
    sibling and measured another build or other tool versions (the site publishes both from this
    directory). A harness- or docs-only commit leaves it fresh.
  - **`mixed_machine`** — the siblings' hardware identity disagrees; cross-runtime ratios are only
    meaningful on same-box siblings.
  - **`mixed_native_build`** — the siblings measured different profile-guided builds (two
    pipeline runs, whose bytes need not agree) or some recorded none; the shared one is
    `native_build`, each sibling's `sources[].native_build`.
  - **`within_noise`** — per-runtime cells whose difference is smaller than the combined noise of
    the two means they divide. A ratio inherits both means' noise while printing neither, so the
    cells that are NOT a runtime effect are named — a reading aid, not a significance test (that is
    `benchmark_baseline_compare`'s Welch job, on a run the composer never sees). A side timed in
    several passes is read on its PASS MEANS (their spread is the error its mean is made of — its
    pooled `cv` is one sweep's spread, larger, and would call real differences noise), needing three
    passes; a one-pass or older sibling is read on its cleaned `cv`, needing ten sweeps. Each entry
    names its `basis` and prints `n` in that unit. It classifies every PAIR of present runtimes (the
    site anchors its columns on node, so a base-only classification would leave the bun/node column
    ungraded), and never names a row listed under `unstable_cells`.
  - **`unstable_cells`** — per-runtime measurements whose cleaned or raw cv passed 10%, whose
    `drift` passed 5%, or whose `pass_spread` passed 5%, marked `⚠` in the tables and on stderr.
    Collected AHEAD of the sample gate: a measured 48% on five timings needs no minimum n to be
    believed. `within_noise` consumes its estimate in the direction where an OVERestimate is
    expensive — it would report a real runtime difference as "no difference", the one verdict a
    reader cannot check against the table — so a thin estimate leaves a cell unclassified, while an
    unstable one is named here.
  - **unequal file sets** (`⚠ files a/b/c`) — each runtime times the files *its* impls passed
    preflight on, so unequal counts mean a sliver of the ratio is file-set, not runtime.
  - **`partial_rows`** — rows one sibling measured and another doesn't carry at all, with no
    recorded load failure to explain the gap (a bare `—` cell otherwise reads identically to an
    impl that couldn't load, so a row added since a sibling's last run is named rather than left
    to the vintage banner). A sibling predating the `unavailable` field is skipped rather than
    accused: with nothing recorded, an absent row can't be told from an unloadable impl.
- **One bench body, runtime-detected.** `bench.ts` detects the runtime
  (`lib/runtime.ts` `current_runtime()`) and selects the runtime-specific artifacts.
  No forked entry; `bench:node:run` is just `node benches/js/bench.ts` plus runtime flags (`--expose-gc`).
  The processes it starts ([Process model](#process-model)) are the same runtime, started with its
  flags.
- **Portable shared modules.** Shared/entry modules use `node:` builtins (Deno
  supports them, so files and subprocesses go through them) + `@fuzdev/fuz_util`'s
  pure modules (`args`, `benchmark*`, `stats`, `time`) — **no `Deno.*`, no `@std/*`**. The only genuinely
  runtime-specific files are the native loader (`ffi.ts` `Deno.dlopen` vs `napi.ts`
  `process.dlopen`) and the WASM target the loader picks. The tools beside the bench run
  under Node from their roots in `roots/`, on gro's host modules. The corpus tools that run
  `target/corpus/tsv_debug` (`strip:corpus:run`, `imports:corpus:run`, `tape:corpus:run`,
  `tape:bench:run`, `corpus:compare:parse:run`, `conformance`) run only from the checkout's root, where the corpus
  loader's paths resolve, and from anywhere else say so first and exit 1; the `tsv_debug`
  freshness guard finds the binary from its own module's location. The
  core's suites are its tests: the divergence detectors plus the other dependency-free `lib/`
  modules' (`node:assert` + relative imports; the fixture-coverage audit also opens a read-only
  handle on `tests/fixtures` through `@fuzdev/gro`), run by vitest under Node (`test:node`).
- **The native row differs by runtime, fairly.** Deno → FFI (`tsv_ffi`, via
  `Deno.dlopen`); Node/Bun → N-API (`tsv_napi`, via `process.dlopen`). Same engine,
  same per-thread doc arena and store reuse, different binding boundary. Both are
  **profile-guided** (`npm run build:bench:pgo`, `lib/pgo_bench.ts`): the addon is the
  shipped addon's own pipeline, and the FFI library — which ships nowhere — a third world of
  it, trained as itself through this harness's own FFI wrapper (a profile applies only to the
  build it was trained on). Each report discloses it as `native_build`
  (../../docs/benchmarks.md §Fairness caveats, the PGO entry).
- **The WASM row uses each runtime's own wasm-pack target bundle** (same
  `tsv_wasm_bg.wasm`, different JS glue) — Deno the `deno` target, Node the `nodejs`
  target — both built with `tsv_wasm`'s `bench` feature, the default export set plus
  `parse_internal_*`. The shipped web bundle is deliberately not used (no published build
  compiles `parse_internal_*`).
- **tsv's rows call the packages' published API over each binding.** The three wrappers
  (`ffi.ts`, `napi.ts`, `wasm.ts`) hand their flat exports to `lib/tsv_api.ts`, which builds
  the packages' own facade over them (`crates/tsv_wasm/npm/api.js` + `api_parse.js`, wired as
  each package's entry wires it: `parse_<lang>` over the raw `parse_tape_<lang>`, decoded by
  `tape_engine.js`), so `parse` / `parse_with_locations` / `format` are a
  consumer's `parse_<lang>(source)` / `parse_<lang>(source, {locations: true})` /
  `format_<lang>(source)`, argument checks included — every third-party row pays its own
  package's front door, and so do these. `parse_internal` stays the raw bench-only export.
  A wrapper whose engine table carries no tape exports fails to type-check
  (`TsvEngine.parse_tape`), and each binding's init asks the tape probe
  (`lib/tape_probe.ts`) that the row's parse runs through the tape — and, over the C FFI, the
  one binding that also emits the JSON wire (`tsv_parse_<lang>`), that it decodes to the tree
  `JSON.parse` makes of that wire, key order included, its regex and BigInt literal values
  (acorn's `RegExp` / `bigint`) spelled as the wire spells them (`lib/js_values.ts`'s
  `json_wire_replacer`).
  The C FFI ships in no package, so its facade is the one tsv would publish;
  `diagnostics/facade_probe.ts` prices the facade against the flat exports
  (../../docs/benchmarks.md §Fairness caveats).

**Dependencies: `package.json` is the source of truth.** Both runtimes consume one `node_modules`:
Deno via `"nodeModulesDir": "manual"` in `deno.json`, Node directly. No jsr or remote deps —
everything imports npm packages by bare specifier or uses `node:` builtins — so `deno.json`
carries only `nodeModulesDir: manual` + `lock: false` (npm integrity is `package-lock.json`'s
job), an `imports` entry mapping the facade's `facade_error.js` specifier to its `.d.ts`, and an `exclude` (per-machine `*.local.*` scratch and the generated `.cache`, kept out of
`typecheck:js`). `@types/node` is a types-only devDependency so `node:` builtins type-check under
`deno check`.

**Install with `npm run bench:install`** (`install_deps.ts`), always — a plain `npm install`
**prunes the `@oxc-parser/binding-wasm32-wasi` binding**, which the installer force-fetches back
(why: ../../docs/benchmarks.md §Updating dependencies). Re-run after a dep bump or a stray
`npm install`. Every harness entry point preflights `node_modules` via
`lib/check_node_modules.ts`:

- **missing** is fatal, with the installer hint;
- **stale** is fatal too (`BENCH_STALE_OK=1` downgrades it to a warning): any exactly-pinned dep
  whose installed `version` differs from the pin (or is absent), each listed as
  `name: pinned X, installed Y`, so a run can't silently measure old installed versions under new
  labels. It compares installed **versions**, not `package.json`'s mtime (which trips on any edit
  to the file and misses an install that didn't take). Range pins (`^4.4.3`) are skipped — a range
  constrains rather than fixes.
- the **`force_installed`** pins are graded too, since `dependencies` is not where they live:
  today the wasi binding above, whose installed version must equal its own pin (the reports label
  its row with that pin, so a skew there is exactly the mislabeling this check prevents); a range
  in that map is refused at the read, so every entry is gradable. Its **absence** is not graded —
  nothing is measured then, so nothing is mislabeled, and the report's `unavailable` carries the
  missing row's cause. The pin covers the named package only: `--no-save` keeps it out of the
  lockfile, so its transitive closure resolves live (`package.json` `//force_installed`).

**Per-runtime impl availability.**

- **`oxc-parser-wasm`** runs under all three, but its binding's two entries split them 2–1 rather
  than by runtime family: the default `node:wasi` entry (`parser.wasi.cjs`) instantiates under
  Node and Deno (Deno only with write access to `/`, which the entry preopens), while Bun, whose
  `WASI` class has no `initialize`, takes the fetch-based browser entry
  (`parser.wasi-browser.js`, `@napi-rs/wasm-runtime` + `WebAssembly`). So `oxc_wasm.ts` sends
  Bun alone to the browser entry, which loads only at some pins (§Known Issues).
- **`dprint-wasm`** runs under all three because the `@dprint/formatter` host loads its plugin
  from a plain buffer (`createFromBuffer` over `node:fs`) with no wasm-bindgen `start` hook and no
  `node:wasi` dependency — verified byte-identical output under all three.
- **`biome-wasm`** runs under all three only because the harness instantiates the wasm itself:
  `@biomejs/wasm-bundler`'s own entry is a wasm-bindgen *bundler*-target build whose
  `__wbindgen_start` hook Bun's ESM wasm handling never calls, so `lib/biome.ts` bypasses it —
  compiling the `.wasm` bytes, instantiating them against the package's glue and calling the
  start hook explicitly (the construction its per-sweep heap reset needs too, §Report files).

## Corpus Comparison

Compare formatting output against Prettier on arbitrary codebases.

```bash
npm run corpus:compare:format -- --all                # the gates corpus view: ../corpora + prettier suites (§Corpus)
npm run corpus:compare:format -- ../some-project      # one project, recursive — NO srcDir filtering
npm run corpus:compare:format:run -- ../some-project  # skip the addon rebuild (freshness-guarded)
```

⚠ For monorepos like `svelte/`, use `--all` instead, to avoid scanning test fixtures. Flags (any
invocation): `--explain` (known divergences + patterns), `--summary` (compact, no diffs),
`--limit N` (per language), `--filter <lang>`, `--strict` (fail on any difference),
`--safety-only` (data loss only), `--json`, `--audit-patterns` (per-pattern corpus coverage with
sample diffs — spot-check for overmatching), `--update` (an unnarrowed `--all` only: rewrite the
per-source pins file, `lib/corpus_format_pins.txt`, from the run — `corpus:compare:parse` takes
the same flag for `lib/corpus_parse_pins.txt`; ../../docs/gate_counts.md §Update ritual). The
`:run` freshness guard is §Artifact Freshness Guard; `BENCH_STALE_OK=1` overrides.

**The comparison tools load tsv's N-API addon at the `corpus` profile, by a parameter.** Every
corpus/conformance comparison entry (`corpus:compare:{format,parse}:run`,
`conformance:{svelte-fixtures,ts-fixtures,ts-repo}:run`, the `conformance` driver,
`diagnostics/biome_oxfmt_diff.ts`, `diagnostics/skip_triage.ts`) is a Node root under `roots/`
that loads its engines through `lib/compare_engines.ts`
(`init_compare_implementations({profile: COMPARE_PROFILE})`, `corpus`, named in
`lib/tsv_artifacts.ts` so `npm run doctor` reports the same addon), and the tools that grade
every implementation (`css:over-acceptance:run`, `ts-repo:over-acceptance:run`) through
`roots/graded_implementations.ts`
(`init_implementations({native_profile: COMPARE_PROFILE})`, beside the `nodejs` WASM bundle), so a
direct run loads
`target/corpus/libtsv_napi.so` — what the build-first wrapper's `build:napi:corpus` produces —
and the freshness guard grades that same file, its rebuild hint naming that task. It matters:
`corpus` is `panic = "unwind"`, so a panic is a reported per-file `panic: <payload>` error the
panic gate fails on, where a `panic = "abort"` build kills the run. The **bench** and **smoke**
tasks deliberately name no profile: unset, the loaders open the profile-guided builds
`build:bench:pgo` stages (`lib/pgo_bench.ts`) — the artifacts they measure. Under Deno a set
`TSV_FFI_PROFILE` would load that cargo profile's plain C-FFI build from `target/` instead, so
the bench (its orchestrator, pre-flight and row processes) and smoke REFUSE one
(`refuse_ffi_profile_override`); the report's `native_build` also hashes the library the rows
loaded and calls it `pgo` only when the stamp names those bytes. No task sets the variable; the
FFI loader (`lib/ffi.ts`) still reads it, which is what the refusal is for.

The comparison tools are library functions over deps returning an exit code (the engines, `HOME`,
stdout, the pins file, `tsv_debug`, read-only directory handles), so their unit suites drive them
over fakes (`corpus_compare_format_test.ts`, `corpus_compare_parse_test.ts`,
`lib/fixtures_gate_test.ts`, `conformance_test.ts`, `lib/compare_cli_test.ts`, and
`compare_runners_test.ts`, which holds every runner they name to a task that exists;
`lib/compare_engines_test.ts` loads the bench install, so it runs in `test:node:canonical`); the roots bind gro's host modules (`roots/compare_deps.ts`). The corpus
loader and the prettier-output cache stay on `node:*`, since Bun's bench runs them. A directory a
tool lists through a handle is walked in code-point order, the order Node's `readdir` gives
(`lib/listing_order.ts`), so a report lists its files in the same order on every filesystem.

`corpus:compare:format:run` sets `PRETTIER_DEBUG=1` so prettier-plugin-svelte's
verbatim-on-error fallback (the whole `<script>` block echoed when the embedded formatter throws)
surfaces as a per-file **error** with a code frame instead of fake-stable prettier output landing
in `unknown` — the tsv_debug sidecar's posture; see `docs/conformance_prettier.md` §Tooling (its triage caveat).

**Prettier-output cache.** The format comparison's dominant cost is prettier over thousands of
mostly-unchanged files, so its oracle calls go through a content-addressed cache
(`lib/prettier_cache.ts`, `.cache/prettier/`), keyed on the source content + parser/filepath
routing + the full options + the canonical-5 pins (incl. svelte, the plugin's peer) +
`PRETTIER_DEBUG` + a schema constant — a hit is exactly equivalent to a live run.

- **Success-only**: errors and semantically-empty outputs are never cached (`put` rejects
  whitespace-only, `get` treats a stored whitespace-only entry as a miss), so the prettier-miss
  heisenbug can't poison it, and hits remove the prettier-side flake from repeat runs; the tsv
  side stays live.
- **Atomic writes** (temp file + `rename`), so an interrupted run can't leave a TRUNCATED entry —
  which the empty guards can't catch and every later run would read as the oracle. A failed write
  is counted, never thrown (the caller reads a throw as "prettier failed on this file"); the run
  reports `prettier cache: N hits / M misses`, plus `/ K writes FAILED` if any did.
- **Scope**: this tool + the conformance driver only — never the bench (it times prettier), never
  the fixture validator (live by design). `TSV_PRETTIER_CACHE=0` disables; `npm run bench:clean`
  wipes.

Output shape (counts illustrative — read them live):

```
Results:
  svelte       166/179 match (92.7%)    | 13 known
  typescript   172/188 match (91.5%)    | 16 known
  ────────────────────────────────────────────────────────────────────────
  total        339/369 match (91.9%)    | 30 known

Known Divergence Patterns:
  fill_101_boundary: 29 files

PASS: No safety violations or unknown differences
```

### Machine-readable output (`--json`)

`--json` emits a single buffered JSON object to **stdout** and routes all
human/progress output to **stderr**, so `2>/dev/null` leaves a clean
`JSON.parse`-able document: a `stats` block plus per-file lists for the statuses
worth inspecting.

```jsonc
{
	"stats": {
		"languages": {
			"typescript": { "total": 27, "match": 11, "known": 3, "partial": 1,
				"unknown": 8, "safety": 4, "errors": 0, "expected_errors": 0 }
		},
		"total": { "total": 27, "match": 11, "...": "..." }
	},
	"safety": [{ "path": "union-parens.ts", "language": "typescript", "bytes": 0,
		"violations": [{ "type": "content_lost", "total": 7,
			"chars": [{ "char": "|", "real": 2, "ours": 28, "prettier": 26 }],
			"missing_lines": [], "summary": "..." }] }],
	"partial": [{ "path": "...", "patterns": ["..."] }],
	"unknown": [{ "path": "...", "diff_summary": "we break (+1 lines): \"...\"" }],
	"errors": [{ "path": "...", "error": "..." }],
	"expected_errors": [{ "path": "...", "error": "...", "expected_reason": "..." }]
}
```

`match` and `known_divergence` files are excluded (their counts live in `stats`) and
full diffs are excluded (`unknown` carries a one-line `diff_summary`), so the object
stays small regardless of corpus size. Works with `--all`, `--safety-only`, and
`--filter`. Automation that just wants the table reads `.stats.total`; triage tooling
reads `.safety` / `.unknown` / `.partial` / `.errors`.

```bash
npm run corpus:compare:format:run -- --all --json 2>/dev/null > report.json
… | jq '.stats.total'        # table numbers
… | jq -r '.safety[].path'   # files losing content
… | jq '.safety[0].violations[0].chars'  # per-char loss (ours vs prettier; real = beyond prettier)
```

## Parse Comparison

Deep-diff tsv's parse output against the canonical parsers (acorn-typescript / `svelte.parse` /
`parseCss`) — the parser-side sibling of the formatting comparison. The shipped span-only wire comes
from the N-API addon by design — the tree its published `parse_<lang>` decodes from the tape: the
WASM artifact runs the same writers' tape copy and decoder, differing only at the boundary, and is
already exercised per-file by the bench preflight and `deno task smoke`. The `loc`-bearing wire
ships through no binding, so the loc arm asks one `target/corpus/tsv_debug loc_wires --stdin`
process for it (`lib/loc_wire_client.ts`: one NDJSON request per document, a parse error or a caught
panic answered as such, so a panic still reaches the panic gate as a panic) — which is why
`corpus:compare:parse` and `conformance` build `build:check`'s world beside the corpus addon. This
is the external oracle the internal identity gates can't provide: fixtures cover curated cases and
the wire-JSON writer is the sole emission path, so a writer bug (e.g. an untranslated position
field) on an uncurated shape is invisible without a canonical-parser comparison at corpus scale.

```bash
npm run corpus:compare:parse -- --all                   # full corpus
npm run corpus:compare:parse -- --all --multibyte-only  # offset-translation slice (riskiest machinery)
npm run corpus:compare:parse -- ../corpora/collections/zzz --filter typescript --limit 100
npm run corpus:compare:parse -- --all --json 2>/dev/null > report.json
npm run corpus:compare:parse:run -- --all               # skip rebuild (freshness-guarded)
npm run corpus:compare:parse -- tests/fixtures --fixtures # each fixture's parse-pinned documents (a `conformance` leg)
npm run wire:audit
npm run wire:audit:terminators
npm run corpus:compare:parse -- <path> --filter svelte --inject --inject-terminators --inject-limit 6
```

**The wire-injection audit** (`wire:audit*`; full reference ../../docs/audits.md §Wire-Injection)
runs the same comparison over MANUFACTURED inputs (`lib/wire_inject.ts`), each variant graded
against its own base file, so a deliberate divergence fixture contributes nothing. Two families:

- **`ws`** widens whitespace inside Svelte tag/block heads, graded on both arms (where the `loc`
  tolerance rows get most of their exercise). A CENSUS (`--inject-limit 0`, every head site); green.
- **`terminators`** injects a lone CR / U+2028 / U+2029 anywhere — the spellings on which
  ECMAScript's terminators and `\n` disagree, so the `loc` differences a terminator adds fall in
  the `two_line_classes` row (the other rows fire there too, on the base file's own shapes) — and
  grades the SPAN arm (plus the definition check) on inputs no fixture and no real repo can reach.
  Document-wide, so a strided SAMPLE; ⚠️ RED BY DESIGN, a discovery tool like `compile:fuzz`.

Only a census is gradeable: a sample's stride divisor is the file's own site count, so a fixture
edit redraws it (measured: one unrelated one-line edit retired 12 of terminators' 194 finding
signatures with every bug intact).

Method: ASTs are **raw-diffed with no pre-diff normalization**; diffs are classified
against the documented divergences (`docs/conformance_svelte.md`) at the reporting
layer only, so a bug in our own divergence reasoning surfaces as an undocumented
group instead of being silently absorbed. The one pre-diff step is no divergence: the
oracle's module dialect is read as tsv's one import/export shape (`lib/oracle_dialect.ts`,
`docs/conformance_svelte.md` §Module dialect). The canonical AST is serialized exactly
like the fixture sidecar (JSON round-trip, BigInt → string, RegExp → `{}`) so corpus and fixture
semantics match; the span-only arm's tree is the npm parse's, whose regex and BigInt literals hold
acorn's `RegExp` / `bigint`, so there those two values are graded against acorn's own for the
literal (`diff_asts`' `ours_form: 'npm'`, `lib/js_values.ts`) — the one exception. Every difference is classified; the per-file cap
(`MAX_DIFFS_PER_FILE`) bounds only what a file KEEPS, per class, so documented entries
never crowd an undocumented one out of the list. A difference at or inside a `loc` /
`name_loc` is never a matcher's question — the `loc` rules below grade it, and anything
they do not claim is undocumented. Diffs are grouped by path signature (array indices
erased) across files; undocumented groups are the actionable output and fail the run
(exit 1).
Parse failures on either side are counted and skipped — `skip_triage.ts` is the
dedicated tool for those.

**Two arms, one run.** Every file is graded twice, and the two arms never blend their
tables.

- **The loc arm** grades tsv's loc-bearing wire (the Rust emitter, via `tsv_debug`):
  1. **The definition check**: tsv's `loc` must deep-equal the shipped
     `crates/tsv_wasm/npm/locations.js` reconstruction of its own span-only wire
     (`lib/loc_cross_grade.ts`, the check `npm run check:loc` runs over the fixture tree).
     A violation is a tsv bug and fails every run, controls included.
  2. **The oracle comparison**, where `loc` has its own rules (`diff_asts`):
     - Each half (`loc.start`, `loc.end`) is graded only where both sides' offset at that half
       agrees (a span difference is graded at the span, and the other half still grades).
     - A tsv `loc` on an object the oracle gives none is the definition's **superset**, accepted
       for Svelte and CSS (`parseCss` emits no `loc`) only for the object kinds
       `LOC_SUPERSET_KEYS` pins — Svelte's reader-built node types by `type`, the acorn-shaped
       nodes Svelte builds itself by shape (`BindDirective.expression:Identifier`, whose braced
       acorn-parsed spelling `bind:value={foo}` keys apart and is never pinned), attached
       comments by list — so an oracle that drops `loc` from a node it used to carry fails
       rather than reading as superset. The pin is a "may only contain" set, since no single run
       meets every kind. For TypeScript a superset `loc` is a difference.
     - A differing line or column is a finding unless a **tolerance row** claims it
       (`lib/loc_tolerance.ts`, Svelte only — TypeScript `loc` is exact against acorn). The rows
       are Svelte's own `loc` departures from the definition, each cataloged in
       `docs/conformance_svelte.md` and recognized by structure — the `_ as ` window before a
       block binding's colon, a lone terminator ahead of the position, the `<script>`
       program, the typed destructure's `end`, the `{#each}` expression — and by a value
       Svelte's model gives: exactly for `annotation_swallow`,
       `program_at_tag` and `typed_destructure_end`; for `each_as_stale_loc` the end of the `as`
       type its acorn read swallowed; for `two_line_classes` the exact count inside a
       `<script>` and a band in a template island (a line one off inside the band is the
       deliberate residual). Every row also requires tsv's own value to be the definition's,
       and each is mutation-tested in `lib/loc_tolerance_test.ts` (a `test:node` suite).

  A tolerated row neither fills the per-file diff cap nor stores an entry: it is counted per row
  (files and sites) in the summary and in `--json` as `loc_arm.rows`, beside `loc_arm.superset` /
  `loc_arm.superset_kinds`, `loc_arm.span_skipped` (halves) and the definition check's `checked` /
  `violations`. An unclassified `loc` difference is an undocumented group and fails the run — a
  bug until a named row claims it.
- **The span-only arm** grades tsv's shipped span-only wire (the N-API addon's parse export) in every
  language: per file, deep-diffed against the oracle's output with every `loc` and `name_loc` key
  removed — the definition `tests/loc_definition.rs` encodes, and the whole of what that wire drops
  (the `character` field Svelte writes lives inside one of those). It reuses the diff engine and
  `DOCUMENTED_MATCHERS` unchanged, so a span difference the loc arm excuses is excused identically.
  An undocumented span-only group fails the run, and so does a file the two tsv wires give
  different verdicts on (one parser behind two writers). Own table; `--json` key `span_only`
  (`stats`, `groups`, `verdict_mismatches`). It diffs exactly the files the loc arm compares, in the
  same per-file pass, so its `compared` equals that arm's by construction. A span-wire panic rides
  the shared panic gate beside the loc arm's — a file whose loc wire throws a plain rejection while
  the span wire panics would otherwise read as both-errored and be skipped. Under `--inject*` it
  runs too, its controls subtracted from its variants like the loc arm's.

**`--fixtures`: a fixture tree as the root.** `corpus:compare:parse tests/fixtures --fixtures` (a
`npm run conformance` leg) grades each fixture's parse-pinned documents and nothing else — its
`input.*` at its `goal` marker's goal, plus the variants an `expected_<stem>.json` pins, the
documents an oracle verdict is committed for (narrower than `check:loc`, which needs no oracle and
also grades every format variant tsv parses) — so the oracle comparison reaches the `loc` rows the
fixtures hold and real code rarely does. Takes neither `--all` nor `--inject*`.

⚠️ **`fixture_declared_divergence` reaches the whole document.** A `_svelte_divergence` input whose
two parses still equal its committed `expected_ours.json` / `expected_svelte.json` (the pair
`fixtures:validate` grades) has EVERY span difference classified `fixture_declared_divergence` —
equivalent to excluding those fixtures from span grading while still grading their `loc` and
`name_loc`. The moment either parse drifts from its pin, every difference grades; until then a
divergence baked into `expected_ours.json` stays invisible here, as it does to `fixtures:validate`.

The documented-divergence matchers live in `lib/parse_divergences.ts`
(`DOCUMENTED_MATCHERS`, each naming its section of `docs/conformance_svelte.md` or `docs/conformance_svelte_ts.md` — a
`test:node` suite, `parse_divergences_test.ts`, checks every named section exists and gives
each matcher the difference it exists for plus a near miss it must refuse) and cover
only the AST-content divergences that parse on both sides. Each is gated on the SHAPE its
catalog entry describes — the values on both sides, the duplicate or the shift that
explains an index, the source bytes (read at the wire's offsets, so a BOM-led Svelte or
CSS file is read without its BOM, as its oracle reads it) — and an arm for a renumbering
reaches only the indices the shift does, never the whole document. The parser-feature
corrections (`using`, v-flag regex, CSS namespaces) make the
canonical parser throw, so they land in the error buckets. When triage confirms a
new group is intentional, add a matcher AND catalog it in
`docs/conformance_svelte.md` (or `docs/conformance_svelte_ts.md` for a TypeScript-parser divergence).

## Parse-Conformance Gates

Three gates run tsv's parsers against an upstream suite, sharing one shape: **verdict parity**
(enforced) plus an **AST-shape** deep-diff (report-only), through the engine
`corpus_compare_parse.ts` grades with (`lib/parse_diff.ts`'s `diff_asts` +
`lib/parse_divergences.ts`'s `DOCUMENTED_MATCHERS`, both node-modules-free and unit-tested in
`test:node`). The shape half grades tsv's shipped span-only wire against the oracle with its
`loc` / `name_loc` stripped (`lib/span_only.ts`), as `corpus:compare:parse`'s span-only arm
does; `loc` is that tool's loc arm's to grade. All accept `-v`, `--json`, and a subtree path;
each has a freshness-guarded `:run` variant that skips the corpus addon's rebuild (`build:napi:corpus`).

```bash
npm run conformance:svelte-fixtures     # builds the corpus addon, then runs
npm run conformance:ts-fixtures
npm run conformance:ts-repo
npm run conformance:ts-fixtures:run -- -v    # skip rebuild; + per-file gap / AST-group detail
npm run conformance:ts-fixtures:run -- --json 2>/dev/null > report.json
npm run conformance:svelte-fixtures:run -- ../svelte/packages/svelte/tests/parser-modern # a subtree
```

**Verdict parity buckets over-rejections** (tsv rejects what the oracle accepts)
into `SANCTIONED` (tsv diverges *deliberately*; shared list `lib/parse_sanctions.ts`),
`KNOWN_GAPS` (tsv wrong; a tracked drop-in gap that must only shrink, an in-file allowlist per
gate), and `unexpected` (a NEW gap — **exits 1**). `over_acceptance` (tsv accepts, the oracle rejects) is a deferred early-error:
reported, not gated. Green at baseline = every gap is sanctioned or tracked.

**Shared gate hygiene** (`lib/fixtures_gate.ts`, the svelte + ts fixtures gates).
The suite INPUTS come from a sibling checkout while the grading parser is the pinned
npm oracle, so full-suite runs compare the checkout's `package.json` version against
the pin and **warn on skew** (non-fatal — a checkout tracking upstream main is
legitimate, but silent divergence isn't). Full-suite runs also **freshness-check the
ledgers**: a `SANCTIONED`/`KNOWN_GAPS` entry that matched no over-rejection fails
the run (delete it when its gap is fixed; update the pattern on an upstream rename)
— the same mirror-the-live-corpus discipline as `scan_audit`'s ALLOW list. Subtree
runs skip both checks.

**Oracles are LIVE parsers, never committed artifacts.** A committed artifact can
drift from the pinned version that defines fixture correctness, and the live parser
is exactly what `corpus:compare:parse` diffs against, so the two stay consistent by
construction.

### `conformance:svelte-fixtures`

tsv's Svelte parser vs **Svelte's own compiler test suite**
(`../svelte/packages/svelte/tests`) — the drop-in-parser analog of test262 (JS) and
the WPT harness (CSS). Entry: `roots/svelte_fixtures_compare.ts` (library `diagnostics/svelte_fixtures_compare.ts`).

Oracle = the live modern parser (`svelte/compiler` `parse(src, {modern:true})`):
`parser-legacy`'s `output.json` is the *legacy* AST, `compiler-errors/_config.js`
encodes *compiler* (analysis-stage) verdicts, and `css` ships compiled CSS, so none
is a correct oracle for a drop-in *modern-parser* replacement. Using the live modern
parser also makes the two trap partitions resolve for free: `loose-*` inputs throw
under the non-loose oracle (→ parity), and analysis-stage `compiler-errors` parse
fine on both sides (→ never miscounted as a tsv bug).

Scope: the canonical `.svelte` INPUTs (`input.svelte`/`main.svelte`/`index.svelte`),
skipping generated `_`-prefixed artifacts, `output.svelte` dups, and the `migrate/`
tree (Svelte-4 migrator inputs). `.svelte.js`/`.ts`/`.css` are out of scope (test262
/ wpt cover those). A merely *lenient parser* is not grounds for a sanction — tsv is
a drop-in for Svelte's parser — so the SANCTIONED list is currently **empty** here.
The adversarial fixture tree exposes many AST-shape edge divergences; triaging each
into the shared `DOCUMENTED_MATCHERS` (which also shrinks the
`corpus:compare:parse` count) or fixing it as a writer bug is a tracked campaign, so
that half does **not** gate yet.

### `conformance:ts-fixtures`

tsv's TypeScript parser vs **acorn-typescript's own test suite**
(`../acorn-typescript/test`, adversarial `input.ts` fixtures). tsv is a drop-in
for acorn + acorn-typescript, so that parser's own regression corpus is the natural
TS edge-case oracle: the shape real-world code can't reach. Entry:
`roots/ts_fixtures_compare.ts` (library `diagnostics/ts_fixtures_compare.ts`).

Scope: every `input.ts` under the suite root (`*.test.ts` / `utils.ts` harness files
excluded by basename). `.tsx`/JSX fixtures parse as ordinary `.ts` here — tsv and
acorn (module mode, no JSX plugin) both reject them, so they land in `parity`.
Sanctions here are deprecated syntax tsv declines (import assertions `assert
{…}`, `TS_FIXTURE_SANCTIONS`). Strict about
setup: a missing checkout (0 scanned) **FAILS** — a run that graded nothing must not
read as a pass; the tolerance point for machines without it is publish Step 3b's
preflight. Unlike the Svelte tree's backlog this corpus is near-clean, so its AST-shape half can
become a gate once its undocumented groups reach zero.

### `conformance:ts-repo`

tsv's TS parser over `../typescript/tests/cases` — the WHOLE corpus, every
single-file `.ts` plus every TypeScript unit of the `@filename` multi-file tests —
using **tsc's OWN baselines as the validity oracle**: a
`tests/baselines/reference/<name>.errors.txt` with a `TS1xxx` code = tsc's grammar
rejects, no `TS1xxx` = tsc accepts. Entry: `roots/ts_repo_compare.ts` (library `diagnostics/ts_repo_compare.ts`). **The
full model — the oracle, the bucket ladder, the four ledgers and their categories,
the reading rules, and the triage loop — is
[docs/conformance_tsc.md](../../docs/conformance_tsc.md);** what follows is the operator's
view.

tsc is authoritative because acorn-ts (tsv's *shape* target) is itself over-lenient;
grading against tsc auto-resolves those leniency cases to reject-parity (no
sanction needed), and acorn's verdict only sub-labels tsv's over-rejections. Every
over-rejection is attributed before it can gate: a goal artifact (parses at
`Goal::Script`, and tsc reads the file as a script), a file tsc's own live parser
refuses (UTF-16 bytes, a shebang under a directive), then a ledger — sanctioned
(kept deliberately, with a category naming the production or tsc's recovery
leniency) or known (to fix). Only an **untracked** over-rejection fails the gate,
whether acorn shares it or not; every ledger is freshness-checked on a full-corpus
run, so a fixed gap must leave its ledger. Over-acceptance (tsv accepts what tsc's
baseline refuses) is split by tsc's live parser into a `parser` half (a question
for the grammar line) and a `checker` half (the deferred early-error posture), both
pinned, neither gating, with a per-`TS1xxx` histogram under `-v` / `--json`. `.tsx`
is skipped; `.d.ts` cases are graded (the bench harvest skips them for a reason of
its own, argued at each `DECLARATIONS`); a multi-file test with a grammar error
anywhere is skipped whole, since the baseline cannot say which unit. In the blocking
`conformance` aggregate, tracked separately from the acorn-suite gate. A missing
checkout, a partial one (baselines or corpus subtree missing), or an empty scan all
FAIL rather than green-skipping. Pins: `TS_REPO_PINS` in `lib/gate_counts.ts`.

### Pre-release aggregate — `conformance` / `conformance:all`

The three gates above plus `corpus:compare:parse --all` and `corpus:compare:format
--all` are the release-cadence correctness gates that run against external oracles
(and so can't live in `npm run check`). The typechecker's `tsc_conformance` tasks
are deliberately NOT legs — `tsv_check` is experimental and may never ship, so its
gates stay on-demand (../../docs/typechecker.md).

`npm run conformance` builds the corpus addon (and `build:check`'s `tsv_debug`, the loc arm's
loc-wire server) once and runs every leg in **ONE process** (`conformance.ts`): the canonical
oracle modules (prettier, the svelte plugin, svelte/compiler, acorn, acorn-ts) load once via the
module cache, each leg gets a timing line, and failure semantics match a `&&` chain exactly
(a leg's non-zero exit code ends the run — fail-fast). `render:audit`, the lone non-JS leg, is a
`cargo` subprocess, a program handle with cargo's variables (`CARGO_PASS_ENV`). The driver takes no arguments; the
per-leg tasks remain the scoped/triage entries. Ahead of the driver, the task chains
`strip:corpus:run` (the type strip vs ts-blank-space, ../../docs/audits.md §Strip Corpus
Differential) and `imports:corpus:run` (the import records vs oxc-parser's module record,
../../docs/audits.md §Import Corpus Differential) and `tape:corpus:run` (`check:tape`'s grades over
real code), each its own process: they load none of the canonical oracles and no addon, only one
`tsv_debug … --stdin` process each.

`npm run conformance:all` runs the pure-Rust **test262 positive gate** FIRST, THEN
the aggregate — so a positive-parse regression trips the quick gate before the
multi-minute N-API legs run. That superset is what publish **Step 3b** runs (skipped by
`--no-check`), after preflighting the oracles + `node_modules`: a missing one **FAILS
a `--wetrun`**, warn-and-skips a dry-run, and any skip is re-warned in the final
summary. The gates themselves fail closed on a missing checkout (0 scanned = FAIL),
so a manual `npm run conformance` can't green-skip a leg. `corpus:compare:format`
there gates on **SAFETY** (data loss) — the intentional style divergences are
non-blocking WARNs, and every SAFETY finding is self-verified in-run (the native
format is re-run and must reproduce byte-identically; nondeterminism surfaces as a
loud per-file error instead — see [§Known Issues](#known-issues)). Both corpus tools
also fail (exit 1) on a run that compared nothing: an empty scope (`No files found`)
or an every-file-errored / every-file-parse-fail-skipped run is a systemic failure —
an oracle or the addon down, or a wrong corpus — never a pass.

**A caught panic hard-fails both corpus tools, on every run** (not just `--all`, and never inside
a bucket). These tools build with `--profile corpus` (`panic = "unwind"`) precisely so a crash is
reported per file rather than killing the run — but the SHIPPED artifacts are `panic = "abort"`
and take the host process down on that same input, so the caught panic would land in the run's
mildest bucket while describing the release's harshest failure. Ungated it reads as one more
`errors` WARN at exit 0 in `corpus:compare:format`, and as a dimmed `parse-fail skipped` line in
`corpus:compare:parse` — where only `--all`'s exact per-source `tsv_errors` pins notice, and
then as "a new over-rejection".

The gate is `gate_on_panics` in `lib/compare_cli.ts`, over the crashes each tool's catches
classified with `is_tsv_crash` in `lib/divergence/panic_errors.ts` (one classifier, so no two
tools can disagree; skip_triage, the over-acceptance tools, the conformance fixture gates
(`lib/fixtures_gate.ts`, `diagnostics/ts_repo_compare.ts`), the bench's pre-flight
(`lib/preflight_sweep.ts`), and the probes take it too, and print the same FAIL block,
`panic_report_lines`, on stderr where stdout holds their `--json`). It classifies what the catch
caught, by TYPE, and only a throw
out of tsv's own call: a `WebAssembly.RuntimeError` is a trap, any trap; a plain `Error` whose
message's FIRST LINE starts `panic: ` is a caught native panic; a `TsvRejection` — what the
binding wrappers throw for a failure the engine RETURNED — never is, whatever its text, since a
rejection's message quotes the source; and a `RangeError` (host stack exhaustion) is no crash
verdict, being a host limit any JS frame on the path can hit. Classification runs BEFORE
`check_expected_error` — those patterns key on file *content*, so a panic on a file that also
holds SCSS would otherwise file as an expected error and vanish from the report.

## Divergence Detection

Automatically detects known divergence patterns from the `conformance_prettier*.md`
family. Internals, the pattern registry, and the pending-work taxonomy live in
[../../docs/divergence_detector.md](../../docs/divergence_detector.md); this is the
operational summary.

- **Safety checks**: differential character-frequency comparison vs prettier detects
  data loss — reports only the semantic chars our output drops/adds **beyond** what
  prettier does (shared normalizations cancel).
- **Pattern detection**: hunk-aware — patterns must explain specific diff hunks, not
  just match global file properties. Detectors live in `lib/divergence/`
  (`patterns.ts`, tested by `patterns_test.ts`); each pattern carries
  `conformance_sections` (which doc sections it covers) and `fixtures` (an explicit
  assertion that it detects those `*_prettier_divergence` fixtures, gated by
  `test:node`'s `fixture_coverage_test.ts`).
- **Classification**: `known` (all hunks explained), `partial` (some hunks
  unexplained), `unknown` (needs investigation), `SAFETY` (data loss).

```bash
npm run divergence:audit -- [--json]
npm run test:node
npm run test:node:canonical
npm run typecheck:js
```

- **`divergence:audit`** runs every pattern against every documented fixture's committed prettier
  forms. Coverage is COMPUTED, not read out of the `fixtures[]` arrays (those are explicit
  assertions, gated by `test:node`, and drift from what the detectors actually see). Exits 1 on a
  genuine gap; listing drift is bookkeeping. Runs under Node (`roots/divergence_audit.ts`) over
  read-only handles on `tests/fixtures` and `docs/` (docs/tasks.md §`divergence:audit`).
- **`test:node`** — vitest under Node over the node-modules-free suites, gated by `npm run check`;
  for the divergence detectors: pattern positive/negative overmatch-rejection cases, safety
  differential cases, and the behavioral fixture-coverage audit (`fixture_coverage_test.ts`)
  driving each detector against its own committed fixtures (input == ours, output_prettier ==
  prettier), failing if a pattern stops claiming a hunk in a fixture it lists; it reads them
  through a read-only handle on `tests/fixtures` (`lib/divergence/fixture_io.ts`). The suites
  import nothing from the bench install (`node:assert`, vitest, the root install's `@fuzdev/gro`,
  relative imports), so CI runs them with no `bench:install` — why they're in the core `check` gate.
- **`test:node:canonical`** — the canonical-oracle test under vitest, NOT gated (needs
  prettier/svelte; run after `bench:install`): asserts the prettier baseline formats with a filepath, so `.ts`
  single-type-param arrows stay `<T>` and `.svelte` ones get `<T,>`, and the `.js` → babel /
  `.ts` → typescript parser routing holds.
- **`typecheck:js`** typechecks the JS/TS the repo owns that this harness and `scripts/` run,
  which `npm run typecheck` (cargo) does not see: `tsc -p tsconfig.bench.json` over the Node
  entries under `roots/` (a glob), then `typecheck:deno` (the Deno row's own files: `lib/ffi.ts`
  and `scripts/pgo/ffi_ops.ts`, which `bench:deno` also runs ahead of the row), then `deno
  check`, which takes DIRECTORIES, so a new subdirectory is covered the day it appears. NOT
  gated, for the same reason: the harness
  imports npm by bare specifier, and CI's `check` job installs no bench node_modules. Run it after a
  harness or scripts change. (The tsv_debug sidecar runs on Node; `typecheck:scripts`' `tsc`
  program checks it.)

  The node-modules-free part of the harness IS gated, mostly for free: `tsc` follows transitive
  imports, so `typecheck:scripts` already covers the loader/guard core through the graph of the
  Node scripts and package suites it holds (check_artifact_freshness, source_mtime, napi,
  tsv_artifacts, runtime, types, reject_probe, locations_probe, gate_counts), and `test:node`'s
  `tsc` program covers the detectors; `lib/ffi.ts`, which only the Deno row loads, is
  `typecheck:deno`'s, outside `check`. `typecheck:bench-core`
  (`tsc -p tsconfig.bench_core.json`) names the modules nothing else in `check` typechecks —
  `lib/wasm.ts`, `lib/harvest_stamp.ts`, `lib/loc_wire_client.ts` (and through it
  `tsv_debug_server`), `lib/fixture_documents.ts`, `lib/error_text.ts`, `compose_reports.ts`,
  `lib/loc_cross_grade.ts` (which `check:loc` imports under Node), and the modules the
  `test:node` suites test — and `scripts/no_package_closure_test.ts` holds each one's closure,
  type-only imports followed, to `node:*` modules and relative files, which `tsc` alone, finding a
  package in any `node_modules` above, would not. It is deliberately NOT the maximal checkable set: the impl wrappers also
  import no package statically, but only because their npm imports are dynamic, and gating them would
  impose that import style on modules whose job is loading npm (../../docs/tasks.md
  §`typecheck:bench-core`). The Node entries under `roots/` and what they import are
  `typecheck:js`' `tsc` half (`tsconfig.bench.json`), ungated like the rest of `typecheck:js`.

"Documented" = every `*_prettier_divergence`-suffixed fixture linked from the
`conformance_prettier*.md` family in any of its three anchor formats (table rows,
list items, prose paragraphs); non-divergence fixture links (match/contrast anchors)
don't count. Coverage is partial by design —
[divergence_detector.md §Traceability](../../docs/divergence_detector.md#traceability).

Two headline numbers answer different questions and must not be conflated:
**detection** is measured (the audit runs `detect_divergences`, the same classifier
the corpus comparison uses — so the language filter and the three-level hunk
coverage are identical); **listed** is bookkeeping (what the `fixtures[]` arrays
say). `partial` is counted apart from `explained` for the same reason the corpus
classifies it apart from `known`: a pattern IS attached, so a binary
detected/undetected metric would read it as covered while hunks go unexplained,
re-introducing at the audit level exactly the masking hunk-aware detection exists to
prevent.

**The report is the work-list** — undetected, partial, ungradeable, and the
(deliberately non-backlog) unlisted bookkeeping. Read the counts live rather than
from any doc;
[divergence_detector.md §Pending work](../../docs/divergence_detector.md#pending-work)
explains what each bucket means and which are worth closing. The subset of partial
fixtures that a pattern also *lists* is
ratcheted by `KNOWN_PARTIAL` in `fixture_coverage_test.ts` and gated in `npm run
check`: a listed fixture going partial fails, and a stale entry fails too, so it
mirrors the live set and can only shrink.

## Benchmark Commands

```bash
npm run bench:install     # one-time: install harness npm deps

npm run bench             # full refresh = bench:perf + bench:conformance + a closing bench:compose
npm run bench:perf        # perf surface: build:bench ONCE, then the three :run legs + compose
npm run bench:deno        # Deno only (no bun needed)
npm run bench:node        # Node only
npm run bench:bun         # Bun only (executes the Node artifacts — N-API + nodejs-target WASM)
npm run bench:compose     # fold whatever report.{deno,node,bun}.json exist → report.{json,md}

npm run bench:conformance        # bench:pins:suites + build:bench + the coverage run
npm run bench:conformance:run    # skip harvest + rebuild (freshness-guarded)

deno task bench:deno:run   # skip the rebuild (freshness-guarded); also :node:run / :bun:run
deno task bench:deno:run -- --json              # JSON output (CI/tooling)
deno task bench:deno:run -- --markdown          # Markdown tables
deno task bench:deno:run -- --verbose           # per-file skip detail (paths + errors)
deno task bench:deno:run -- --save-report       # force-overwrite the committed report on a limited/filtered run
deno task bench:deno:run -- --save-baseline     # save current results as baseline
deno task bench:deno:run -- --compare-baseline  # compare against saved baseline

npm run bench:clean       # wipe local-only (gitignored) bench state
```

- Every bench task builds the runtime's artifacts first; `:run` skips that, guarded against stale
  artifacts (§Artifact Freshness Guard). The native pair is profile-guided (`build:bench:pgo`):
  a stamp-hit skips it in seconds, but after an edit that reaches the binaries it reruns the PGO
  pipeline (instrumented builds, training, profile-use builds, the gates) — minutes. That
  includes `bench:conformance`, though its coverage is build-invariant (byte-identity is a
  gate): every native row means every one, so it needs `../corpora` at its pin and
  `llvm-tools-preview` like the perf legs. Each standalone leg builds the WHOLE artifact set
  (`build:bench`), not just the half it executes — every report carries the same tsv size rows
  (./docs/tasks.md §`bench:deno`); a `:run` leg warns when a size-only artifact is stale.
- `bench` closes with its own `bench:compose`: `bench:perf` composes too, but before
  `bench:conformance` rewrites the report whose vintage the combined one carries
  (./docs/tasks.md §`bench`).
- Flags are shown for `:deno:run`, same for the others. Full runs overwrite the committed report
  anyway (`--save-report` is for limited runs); the timestamped pair is always written.
- `bench:clean` wipes `baseline.json`, the timestamped results pairs, and the harvest caches,
  preserving the committed `report.*` files (the glob is anchored on a leading digit —
  timestamped files start with a year).

Environment variables (any runtime's `:run`):

| Variable | Effect (default) |
| --- | --- |
| `BENCH_LIMIT=5` | files per language (all) |
| `BENCH_FILTER=bits-ui` | path pattern (none) |
| `BENCH_PASSES=2` | fresh processes each row is timed in (3) |
| `BENCH_DURATION=10000` | ms per PASS of a row (5000; conformance mode 15000) |
| `BENCH_WARMUP=10` | warmup iteration FLOOR per pass (3) |
| `BENCH_WARMUP_MS=2000` | every pass also warms at least this many ms of wall time (5000) |
| `BENCH_MODE=union` | per-impl iteration (intersection) |
| `BENCH_CORPUS=conformance` | corpus/surface selector (perf) |
| `BENCH_STALE_OK=1` | run despite stale artifacts (off) |
| `BENCH_COVERAGE_ONLY=1` | coverage-only run, no timed phase (what `bench:conformance:run` sets) |
| `BENCH_FORCED_ASYNC=1` | add the tsv-forced-async control row (diagnostic; off) |
| `BENCH_GC=1` | call `globalThis.gc()` between iterations (off — not a uniform bias; see docs/benchmarks.md) |
| `BENCH_ALLOW_MISSING=1` | tolerate a partial corpus |

Warmup is time-floored because a fixed count left fast rows still tiering inside the measured
window (negative drift on every runtime), and JSC keeps tiering for seconds, so 1 s was not enough
for bun. A pass warms for `BENCH_WARMUP` sweeps and `BENCH_WARMUP_MS` of wall time, whichever ends
later (`bench_row.ts` `warm_up`) — neither keyed on anything a row measured, in its own process or
pre-flight's. One protocol per row on every runtime, no tier keyed on a row's own timing — per pass:
a sweep floor of 8, the `BENCH_DURATION` budget, warmup ≥ 5 s and ≥ 3 sweeps — and every row runs
`BENCH_PASSES` passes.

#### Process model

A timed run is **several processes of one runtime**, started one at a time by `bench.ts`:

| Process | Script | Holds | Does |
| --- | --- | --- | --- |
| orchestrator | `bench.ts` | no engine, no corpus | starts the others one at a time and awaits each; pools the timings; writes the report |
| pre-flight (one) | `bench_preflight.ts` | the corpus + every implementation | runs every row once per file untimed, grades the run's standing claims (no tsv crash, perf coverage, the conformance pins, byte parity between tsv's bindings), writes each group's timed file set and a snapshot — then exits |
| row (one per row per pass) | `bench_row.ts` | ONE engine + that row's file set | warms, times its sweeps, reports, exits |

- **Why a process per row.** Timed back to back in one process, the rows moved each other's
  numbers: engines that share code shape each other's type feedback, the collector sizes its young
  generation from whatever has been allocating, and a wasm heap one row grew stays grown for the
  next. A forced collection between rows resets where a row starts, not the regime it runs in. A
  row's process loads only what the row calls — `init_row_task` (`lib/implementations.ts`)
  initializes one slot, narrowed to the row (`InitScope`): the two multi-engine impls load one
  engine (`canonical` prettier OR svelte/compiler OR acorn, `oxc` oxc-parser OR oxfmt), and they,
  tsv's bindings and biome probe only the row's own call on its language (a tsv row names its
  binding call — `BenchmarkTask.binding_call` — since the default parse and `{locations: true}`
  share one facade call) — an init probe of another export, or of the row's under another option,
  would run it through the call sites the row is about to be timed on.
- **Why pre-flight is its own process.** It needs everything loaded, which is a large resident
  heap; it exits before the first row is timed, so the timed rows run on a machine that holds
  neither the corpus nor a dozen engines.
- **Passes.** Each row is timed in `BENCH_PASSES` fresh processes. A group's passes run back to
  back, each taking its rows in a different order (`lib/bench_plan.ts` `pass_order`: the
  registration order, its reverse, then both started further round the list), so no row keeps one
  predecessor — what a fixed order would still carry between rows is the machine itself (the row
  after a long sweep starts hotter). A row's statistics pool its passes (`summarize_passes`;
  how, under [Report files](#report-files)).
- **What the passes publish.** Per row `pass_spread` — its slowest pass mean over its fastest —
  which is the reading no single process can make: a level that depends on the process the row was
  drawn in publishes a quiet `cv` from any one process. For the run, `process_noise` — the same
  comparison over every pass pair of every row, a process-level A/A for free.
- **How they talk.** A child is started on the path of a JSON spec and writes one JSON result to
  the path the spec names (`lib/bench_protocol.ts`), under the run's scratch directory
  `results/.run-<report tag>-<pid>/` (one per run, so concurrent runs never share one; created
  empty, removed on a clean exit, gitignored). stdin and stdout stay the terminal's. A timed file
  set is written whole — contents included — by the pre-flight process, so a row sweeps
  byte-for-byte what pre-flight accepted, a harvested stylesheet that exists in no file on disk
  included, and loads no corpus machinery to do it. The row's process decodes each file's content
  again from its UTF-8 bytes, so it holds the strings as a file read does: under JSC one
  `JSON.parse` of a set with any non-Latin-1 file returns every string 16-bit, which timed up to
  ~1.5% slower on bun alone.
- **A build mid-run ends the run.** Every pass loads the artifacts from disk again, so pre-flight
  records the bytes of the ones it graded (a sha1 per executed artifact — by content, since a
  no-op `build:bench` re-stamps mtimes) and each row's process checks them before it loads
  anything (`assert_artifacts_unchanged`, `lib/check_artifact_freshness.ts`): a later pass would
  otherwise time a binary pre-flight never graded. Don't build in this checkout while it runs.
- **A failed child ends the run** with no report written: the child has already said why, and the
  orchestrator names which child it was and prints the command that re-runs it alone against its
  spec. The run's directory is then KEPT (its spec and file set are what that command reads);
  `npm run bench:clean` removes it.
- **A child that hangs after reporting** is killed and its result kept. A child's result is its
  last act, renamed into place whole, so once it exists the measurement is done and only teardown
  is left — and teardown has deadlocked (once, a Node row: result written, then parked on futexes
  inside `exit(0)`). The orchestrator awaits each child, looking for its result once a second, and
  kills one still running `EXIT_GRACE_MS` (30 s) after reporting; the report names it in
  `exit_hangs`. Any other way a child ends without exit 0 still ends the run — a row that hangs
  BEFORE reporting included, once it passes its deadline: three times what its warmup and window
  floors cost at its pre-flight sweep time, plus five minutes for start-up (`lib/bench_plan.ts`
  `row_deadline_ms`), so a stalled row ends the run in minutes rather than hours.
- **Interrupting** stops the run at once, whether the signal reaches the whole foreground group
  (Ctrl-C) or the orchestrator alone, which takes the child in flight down with it.
- **Deno permissions** live in one place, `lib/bench_child.ts`: the `bench:deno:run` task grants
  the orchestrator only what it does itself (read, write `results/`, run `deno` and `git`), since
  Deno hands a child none of its parent's permissions. A child may write only the run's directory;
  only pre-flight may spawn (git, gzip, deno, rsvelte-fmt) or reach the network — a timed row's
  process can do neither, so a row that tried would fail rather than be measured doing it.
- **Wall time** is several times the one-process run's: every pass of every row pays its own
  start-up, engine load and warmup, and slow rows are floor-bound in each pass. `BENCH_PASSES` is
  the dial; `BENCH_PASSES=1` is a single draw per row with no spread to report.

`npm run bench` regenerates EVERY committed artifact the site consumes, reusing the node
artifacts the perf half just built for the coverage run. It FAILS FAST if node or bun isn't
installed — `bench:runtimes` preflights `bench:perf` — rather than discovering the miss after two
of the three siblings were regenerated and `bench:compose` skipped, leaving the committed combined
report stale against fresh siblings. ⚠️ Its node arm asks what the binary IS, not whether the
name resolves: `deno task` prepends its node-compat shim (`~/.cache/deno/node_compat_bin/node` →
the deno binary) to PATH, so `which node` succeeds inside every `deno task` run on a machine with no
node — and that shim RUNS the harness, where `current_runtime()` reports `deno` and `bench:node`
overwrites `report.deno.*` rather than producing a node sibling. `globalThis.Deno` is the tell the
shim cannot hide. Without bun (or Deno, for its row), run the per-runtime tasks you DO have —
each writes its own sibling and `bench:compose` folds whatever exists.

**Conformance measurement** is per-tool PARSE COVERAGE over the fixtures-only `conformance` view →
`report.conformance.node.{json,md}`. Specific to this surface:

- **`tsc` is a row here and only here** (`lib/tsc.ts`): the language's own parser is a verdict,
  not a speed, so the published throughput tables would misread it (flipping it on for perf is a
  one-word change at its registration site).
- **`oxc-parser+semantic` and `yuku+semantic` are rows here and only here**: the two tools with
  their opt-in semantic pass on (`showSemanticErrors`, `semanticErrors`). Both ship it off and leave
  many early errors to it, so a default row alone understates what they refuse in the must-reject
  tables. `assert_semantic_pass_swings` proves at init, at each goal and language mode, that the
  option lands and the default stays off.
- **JS files are read as JS here and only here** (`SourceFile.js`): oxc, yuku and swc take their JS
  mode on a `.js` / `.mjs` / `.cjs` file, coverage and must-reject sets alike, because a TypeScript
  mode refuses valid JS (`with`, a `var` sharing a function's name under a semantic pass). tsv and
  acorn-typescript have the one grammar, and tsc's JS kind reaches the same verdicts.
  `assert_js_mode_swings` proves at init that each mode lands. The perf corpus stays TypeScript
  throughout, so a timed row does one kind of work.
- A **per-source coverage table** sits under each group's aggregate line, because the aggregate
  blends corpora answering different questions: on the tsc corpus `tsc` is the ORACLE (100% by
  construction — the harvest keeps exactly what it accepts), as `svelte/compiler` is on the Svelte
  set, while on test262 and the prettier suites it is an independent parser. Read the source rows;
  the aggregate is a summary, not the finding.
- **Coverage-only + node-only by design** (`BENCH_COVERAGE_ONLY=1`): coverage is a pre-flight
  product, so the timed phase is skipped (reclaiming a fixed floor of full-corpus sweeps per row —
  the warmup floor plus the measured one — that no consumer reads), and it's runtime-invariant
  (same parser engine; the site folds a tool's native/wasm variants into one per-engine row), so
  one node run is the whole surface. Entries carry null timing; no throughput/comparison sections;
  baseline save/compare are no-ops.

The timed parse-throughput over this adversarial corpus has no consumer, so no task produces it;
to investigate, run `BENCH_CORPUS=conformance node --expose-gc benches/js/bench.ts` (coverage flag unset) — it
overwrites `report.conformance.node.*`, so re-run `bench:conformance:run` after.

### Compile bench

`npm run bench:compile` (Node only, on demand; ../../docs/tasks.md §`bench:compile`) times the
bench's pinned Svelte, stock, against the same Svelte with tsv's parse swapped in — the parse
swap `npm run compile:via-tsv` grades for output parity (`lib/svelte_swap.ts`, its adapter and
override; ../../docs/compile_tooling.md §Parse-Swap Check). Not a leg of `bench`, `bench:perf`,
`bench:compose` or `check`, and nothing tsv.fuz.dev reads.

- **The sides** are one Svelte install, `node_modules/svelte` (the exact `svelte` pin), so one
  release by construction; the swap refuses a Svelte its adapter was not read against
  (`ADAPTER_SVELTE_VERSION`). tsv's side is this checkout's profile-guided N-API addon — the one
  every native bench row loads — behind the npm facade's `parse_svelte`: `bench:compile` builds it
  first (`build:bench:pgo`), `bench:compile:run` refuses a stale or unstamped one, and every row's
  process re-checks its bytes against the ones the run started with. Every `svelte+tsv` process
  compiles one probe untimed and refuses to run unless it parsed through tsv — a hook that failed
  to take would otherwise publish stock's time as tsv's.
- **Groups and rows** keep the `<operation>/<language>` grammar: `compile-client/svelte` and
  `compile-server/svelte` call `compile()` with vite-plugin-svelte's production options
  (`dev: false`, `css: 'external'`, no `modernAst`, so the legacy AST conversion runs as it does
  in a real build); `compile-parse/svelte` calls the internal `parse`
  (`phases/1-parse/index.js`) behind the `state.reset` `compile()` makes first, without which
  module state (the warnings list, the filename) would carry from one call to the next. Rows:
  `svelte` (stock), `svelte+tsv` (the swap) and, in the parse group, `tsv+locations` — the one
  `parse_svelte(source, {locations: true})` call the adapter makes, so `svelte+tsv` minus it is
  the adapter's cost. Every call passes one constant filename (`COMPILE_FILENAME`).
- **Corpus**: the perf view's `.svelte` files, refused if any is not from a third-party
  collection (the author's own are the native addon's PGO training input). Each group times
  the files no row of it failed (`intersect_accepted`), and the report lists each dropped file
  with its rows' errors. A `compile()` group also counts the timed files whose JS or CSS differs
  between the sides — there the swapped compile does different work.
- **Process model** is the bench's own, reused rather than copied: an orchestrator
  (`bench_compile.ts`) holding no compiler, one pre-flight process
  (`bench_compile_preflight.ts`, the swap installed before any compiler loads, so it runs every
  row + the corpus), and every row of every pass in a fresh `bench_row.ts` process
  (`init_compile_row_task`, told apart from a registry row by its `svelte_dir`) — a stock row's
  process installs no hook at all — passes rotated by `pass_order`, pooled by
  `lib/bench_pool.ts`, flagged by `unstable_readings`, under the same `BENCH_*` variables
  (`BENCH_MODE` aside: always intersection).
- **Report**: `results/report.compile.node.{json,md}` on a full run or `--save-report`, the
  timestamped `…_<commit>.compile.node.*` pair always; its own schema (`version`), apart from the
  perf reports'.

### Harvests

```bash
npm run bench:harvest              # everything = :suites + :svelte-styles
npm run bench:pins:suites          # the conformance-view group (five SUITE caches + the CSS reject pin); the pin-freshness preflight
npm run bench:harvest:wpt          # ../wpt/css <style> blocks (outside <script>) → .cache/wpt_css
npm run bench:harvest:test262      # graded positives → .cache/test262_files.json, parse negatives → .cache/test262_negatives.json (runs cargo)
npm run bench:harvest:ts-repo      # tsc-corpus valid + rejects lists → .cache/ts_repo_{files,rejects}.json
npm run bench:harvest:svelte-rejects    # svelte/compiler-rejected Svelte files → .cache/svelte_parse_rejects.json
npm run bench:harvest:prettier-jsx      # Prettier .js fixtures its babel parser reads as JSX → .cache/prettier_jsx_files.json
npm run css:over-acceptance:pin    # CSS_REJECTS_PIN alone (oracle only, no build) — no cache, just the stamp
npm run bench:harvest:svelte-styles     # perf-view .svelte <style> blocks per snapshot collection → .cache/svelte_styles/<collection>.css
```

Each runs under Node on gro's host modules (`roots/<harvest>.ts` over `roots/harvest_deps.ts`;
`../../docs/tasks.md` §`bench:harvest` has their reach): a harvest writes its caches and its
stamp beneath `.cache` and nothing else, and reaches no network. Each library's suite drives it
over fakes (in `test:node`); nothing here harvests in a test.

Idempotent; warn-and-skip when the source checkout is absent. The suite legs are
FRESHNESS-STAMPED (`lib/harvest_stamp.ts` — every stamp is listed in the `HARVEST_STAMPS` table, `lib/harvest_stamp_table.ts`,
which the scripts read their paths from and `npm run doctor` walks): a grade whose stamped
inputs — the source checkout COMMIT(s) + the pinned count + oracle pins — are unchanged skips
instantly (the test262 leg saves a release-mode grade; the ts-repo leg stamps the tsc VERSION too,
since tsc is its oracle and a bump can move a file between its two lists with the checkout
unchanged); pass `--force` after changing harvest/grading LOGIC, which the stamp can't see.
`svelte-styles` is stamped too, on the `../corpora` snapshot's `collections/` tree id (not its
commit — a tooling commit there moves no corpus byte), its exact block pin
(`SVELTE_STYLES_BLOCKS_PIN`), and the perf view's entry list (a collection joining or leaving the
bench changes what the harvest reads with no checkout moving), and the loader's filter fingerprint
(`corpus_filter_fingerprint`, below): unchanged inputs skip the walk, and a
moved count fails before writing like every other harvest.

**Two groups, because the corpus VIEWS decide who needs which cache.**
`bench:pins:suites` is the conformance-view group: the five suite caches (`suite`-tier, or an
exclusion list over one — so they act in the CONFORMANCE view and nowhere else) plus
`css:over-acceptance:pin`, which harvests nothing (nothing consumes the CSS reject list, so it is
rebuilt live) but grades `CSS_REJECTS_PIN` over the same view and stamps the same way. `WPT_CSS_HARVEST_PIN` is stamped beside them but cannot
stand in for `../wpt`'s commit: it is a file COUNT, and an edit to an existing wpt
test moves the CSS this pin grades without moving it.

`bench:harvest:svelte-styles` produces a `benched` entry, so it appears in the PERF and GATES
views and never in the conformance one. Each caller therefore takes one group: `bench:perf` chains the styles harvest alone (its own view
holds it), `bench:conformance` chains the suites alone (its holds those), and `npm
run conformance` — whose corpus legs read the `gates` view — chains the suites as
its PIN-FRESHNESS preflight and the styles harvest later, immediately ahead of those
legs. `bench:harvest` runs both and stays the manual refresh-everything entry point.
The split is also what keeps that preflight tolerant: every suite leg is
`--if-present` and warn-skips an input it cannot see, while the styles harvest loads
the perf view, where every snapshot collection is REQUIRED, and fails outright — which is why
it is not in front of the repo-local compile-fixture gate.

**What "an input it cannot see" means is the loader's to decide, not each leg's.**
A pinned count is a claim about the WHOLE corpus, so the two reject pins and the
prettier-jsx harvest load through `load_pinned_language_corpus` (`lib/corpus.ts`),
which takes the `{ complete_for: <language> }` missing-entry policy: an absent entry
that could hold that language refuses the load — **`optional` ones included**, since
`optional` says only that an ordinary run may proceed without it — while one that
cannot hold it warns and is skipped. The helper owns the `--if-present` answer too:
an absent entry, and nothing else, comes back `null` for the leg to warn-skip. That is what lets
the svelte-rejects leg harvest its full set on a machine with no wpt/test262 caches (css/js — no
Svelte) and still refuse, warn-skippably, when `../prettier-plugin-svelte` is gone. Spelling the tolerance as a plain "allow
missing" instead is the bug this shape exists to prevent: the leg then grades a
short corpus and reports it as `pinned count mismatch … re-pin in gate_counts.ts`,
which is the one diagnosis that is never right for an absent input. Reach for that
helper, not a bare `CorpusLoader`, whenever the number coming out is compared to a
constant. A pin that is a claim about SOME of the view's entries names them (`only`,
the prettier-jsx harvest: the Prettier JS suite alone) — the loader then walks and
refuses over those entries and no others, so the grade neither reads the many files its count
ignores nor fails on a harvest cache it never consults.

**A stamp records every checkout its grade READS, not the one it is named after.**
Both reject pins are measured over THREE, and neither list is guessable from the
name: `CSS_REJECTS_PIN` over `../svelte` + `../prettier` + `../wpt`, and
`SVELTE_REJECTS_PIN` over `../svelte` + `../prettier` + `../prettier-plugin-svelte`
— both prettier suites ship `.html`, which the loader reads as Svelte, and both contribute
rejects. A contributor left out is the whole failure mode: its pull leaves the stamp reading fresh over a corpus that moved under it,
and `GATE_CHECKOUT_IDS.pins` then records a provenance the grade doesn't have.
`gate_counts_test.ts` grades that each pin names AT LEAST one checkout, which
structurally cannot see a missing second — so the stamp's `checkouts` table
(`lib/harvest_stamp_table.ts`) and that `pins` list are kept in agreement by hand.

A checkout is not the only kind of input. Every stamped grade that loads a corpus VIEW also
stamps:

- that view's **ENTRY LIST** (`corpus_view_paths`) — the styles harvest the perf view's, the
  svelte-rejects and prettier-jsx harvests and the CSS reject pin the conformance view's — because
  an entry joining or leaving changes what the grade reads while every checkout stays put; a stamp
  keyed on checkouts alone would skip that re-harvest and leave the cache short under a green
  stamp. The list's ORDER is part of the stamp, so `corpus_entries()` keeps it stable — table
  order, then manifest order — and a collection placed off the bench (`perf: false`) leaves the
  perf stamp untouched.
- a fingerprint of the loader's per-file **FILTERS** (`corpus_filter_fingerprint` —
  `lib/prettier_fixtures.ts` + `lib/corpus.ts` by source text), because a filter change moves what
  the view yields with every checkout and the entry list unmoved (a Prettier validity-filter change
  moved `CSS_REJECTS_PIN` that way; an exclusion or extension edit in `lib/corpus.ts` would move
  the perf view the same way).

**Why the preflight exists.** Those count pins are re-derived by no other cadence —
`npm run check` re-derives no pin; its two sibling-checkout legs (`roundtrip:audit:prettier`,
`discovery:audit`) grade properties, not counts — and a checkout that moves between
upstream RELEASES gives `pins:audit` no version to fail on, so they could go stale unnoticed
(the two suite-only checkouts, `../wpt` and
`../test262`, are in `GATE_CHECKOUT_IDS` for the same reason, so
`pins:audit:checkouts` names them when they move). The stamps are what make the leg
cost under a second when nothing has moved. Two of the pins have a second grader:
`TEST262_POSITIVES_PIN` (its Rust twin, in `conformance:test262`) and
`CSS_REJECTS_PIN` (the conformance coverage run, `bench_preflight.ts` `enforce_css_reject_pin`
— the oracle row's `parse/css` skips ARE the reject set). The two exclusion-cache
pins, `SVELTE_REJECTS_PIN` and `PRETTIER_JSX_PIN`, get a weaker check from the same
run: it refuses to publish over a cache whose size is not its pin, or an absent one
without `BENCH_ALLOW_MISSING=1` (`enforce_exclusion_caches`). Run the group standalone
after a `../wpt` / `../test262` / `../svelte` / `../prettier` update — and EXPECT a
pinned count to trip after a source pull
([../../docs/gate_counts.md](../../docs/gate_counts.md)): re-pin in
`lib/gate_counts.ts` deliberately, and re-record the commit there.

### Report files

Each runtime saves to `benches/js/results/` as timestamped files plus a committed
`report.<runtime>.{json,md}` pair. The conformance surface writes
`report.conformance.node.{json,md}` instead — a separate committed surface that never clobbers the
perf reports and is invisible to `bench:compose` (which globs the exact perf filenames). To
publish to tsv.fuz.dev, run `npm run update-benchmarks` in `../tsv.fuz.dev` — its copy list names
these files exactly, so renaming a report artifact means updating that script in the same change.
Its `src/routes/docs/benchmarks/benchmark_data.ts` likewise MIRRORS the JSON shape below, field for
field and version note for version note, so a new top-level field here is a change there too — it
declares them optional and degrades on an older report, which makes the drift silent rather than
loud.

**tsv's rows are named for the packages' API.** `tsv` (the native binding — FFI under Deno,
N-API under Node/Bun) and `tsv-wasm` are each package's default call, made through the packages'
facade (`lib/tsv_api.ts`): the span-only parse (on the tape route) in the
`parse/*` groups, the format in the `format/*` groups. So a row is identified by `group` + `name`,
never `name` alone. A variant is named for what it adds — `+locations` for the option
(`{locations: true}`: the default parse's tape decoded with `loc` built in; perf surface only), `-internal`
for the bench-only parse that hands JS nothing — `tsv-internal` under Deno alone, since the N-API
addon Node and Bun time is the shipped one, which compiles no `parse_internal_*`
(`RUNTIME_SCOPED_ROWS` in `lib/runtime.ts`, which the composer reads so the row's absence there is
no partial row). Third-party rows read the same way: the package's
name for its default call, a suffix for an option (`rsvelte-parse-skip-expr-loc`).

**The report JSON** (per-runtime schema version `bench.ts` `REPORT_SCHEMA_VERSION` — a committed
report says which version wrote it, and lags the schema until the next refresh; the combined
compose report carries its own version; coverage-only runs add `coverage_by_source`, and full
ones from `version` 26 `rejection_by_source` — the must-reject tables, `lib/reject_sets.ts`) carries,
beyond timing stats:

- top-level `runtime`; a `machine` block (`cpu_model` + `os`/`arch` + `runtime_version` — the
  numbers are machine-relative, so this travels with them; excludes hostname and volatile fields
  so it doesn't churn); `corpus_kind` (`perf` | `conformance`); per-language `corpus` totals;
  `corpus_sources` (per-entry loaded file counts + a `by_language` split summing to `files` — the
  composition disclosure — each with its upstream `repo` link); from `version` 22,
  `corpus_by_origin` (files and bytes per manifest `origin` and language — the corpus each
  group's one mixed timed set is drawn from; perf only); `corpus_snapshot` (the
  `fuzdev/corpora` commit every real-code source was read from, absent on conformance-only runs);
  `versions`; from `version` 23, `native_build` (`loaded` — the library the native rows
  loaded, hashed; `build` — `pgo` only when the stamp names those bytes, `plain` when it names
  others, `null` with no stamp; the stamp's `bindings` with each profile's sha256 and what it
  was trained through, the `training` collections, and `disjoint_from_timed_corpus` —
  whether no training collection is one the run's corpus loaded, `null` when the corpus holds
  no snapshot collection — the md's **Native build:** line); and `binary_sizes` (each with
  `gzip_bytes`, from `version` 26 `js_bytes` / `js_gzip_bytes` — the JS loaded beside the
  binary, `JS_BUNDLES` — and on tsv's native rows `build` — `pgo` for a slot whose bytes the stamp
  names, `plain` for the size-only FFI subsets or an unnamed slot).
- per `entries[]` row: `runtime`; `files_processed`/`files_total` (per-impl preflight coverage —
  the `Coverage:` line); `files_iterated` (the timed set — the `Files (intersection):` count) and,
  from `version` 15, `files_iterated_digest` (a hash of that set's sorted paths — what
  `compose_reports.ts` compares across runtimes, since equal counts never proved equal sets); the
  RAW-timing stability readings `cv_raw` / `drift` / `raw_sample_size` / `outlier_ratio` beside the
  cleaned `cv`; the protocol ONE PASS of the row ran under (`warmup_iterations` /
  `min_iterations`); from `version` 18, `settled_heap_bytes`; and, from `version` 21, `passes`,
  `pass_mean_ns` (each pass's mean sweep, over its own cleaned sweeps) and `pass_spread`.
- top-level, from `version` 21: `process_noise` (`pairs`, `median`, `p95`, `max`) — how far two
  fresh processes of the same row sat apart, over every pass pair of every timed row. `null` on a
  coverage-only run and on a one-pass run.
- top-level, from `version` 21: `exit_hangs` — the children killed after writing their result
  because they hung in teardown ([Process model](#process-model)); their results stand. `[]` when
  healthy.

**Every timing statistic is over the row's passes** ([Process model](#process-model)), each
family over the set it means across processes (`lib/bench_pool.ts` `pooled_stats`):

- **The mean** (`mean_ns`, `ops_per_second`) is the passes' own means weighted EQUALLY, each pass
  cleaned of outliers on its own (`pass_mean_ns`). Per pass, because the cleaner is for transients
  inside a process: over the pooled series it reads a level shift between two passes as outliers
  and trims a minority pass in part or whole. Equally, because each pass is one draw of the process
  the row runs in — weighting by sweep count would make a duration-bound row's mean the harmonic
  mean of its passes, leaning toward the faster draw.
- **The dispersion** (`std_dev_ns`, `cv`) and `min_ns` are over every pass's cleaned sweeps around
  that mean, so `cv` includes the variation BETWEEN processes; `cv_raw`, the percentiles,
  `max_ns` and `raw_sample_size` are over every raw sweep (a floor-bound row's `raw_sample_size` is
  `min_iterations × passes`).
- **Not pooled:** `drift` is taken within each pass and the row carries the pass furthest from zero
  (a level shift between two passes is not a cost that moved while a process was measured — that
  is `pass_spread`'s), and `settled_heap_bytes` is the median over the passes.

**`--compare-baseline` reads pass means.** Its Welch test treats its samples as independent draws,
and the sweeps of one process are not — they share that process's level — so with several passes
each row is compared on its pass means (n = passes, the sd between them), and a level that only
moved between processes no longer reads as a significant regression. A few passes then need a
larger difference to call one real, which is what a few processes can honestly tell apart. The
within-pass noise the library's cv gate no longer sees is printed beside the comparison from the
§Unstable Rows readings, and so is a pass count that differs from the baseline's (a one-pass run
compares sweeps, as before, and raises its sweep floor to ten for them).

**Why the raw readings.** A row whose cost moved WHILE it was measured (biome's wasm heap leak,
below, once tipped Node into a slower regime mid-row) has its second mode deleted or blended by the
MAD cleaner, so `cv` can read quiet over a mean that is neither mode; `drift` — the median of the
second half of a pass's timings against the first's — sees it, and its SIGN is the mechanism
(negative still warming up, positive degrading). Warmup is floored by time (≥ `BENCH_WARMUP_MS` of
wall per pass), so a fast row doesn't enter its window still tiering; there is no
timing-keyed tier, and no row carries a different floor from the rest.

**Why `pass_spread`.** The readings above are all taken inside a process, and a row whose LEVEL
depends on the process it runs in reads quiet in every one of them: bun's allocation-heavy pure-JS
rows (prettier, postcss) have sat at two levels a tenth apart from one run to the next, each with
a quiet `cv`. One process per row per pass draws that level several times in one run, and the
spread between the draws is published instead of hidden.

**`settled_heap_bytes`** is the JS heap (`heapUsed`) the row's warmup began from, read straight
after a full collection in the row's own process — its engine and its file set, nothing else — a
diagnostic. JSC schedules its next collection in proportion to the live heap, so an
allocation-heavy pure-JS row under bun can run measurably faster from a larger settled heap; V8
rows do not move with it. Compare it first when one bun row reads differently in two runs: equal
readings rule the heap out. Across runs of ONE runtime only — JSC's `heapUsed` counts the memory
its heap answers for (wasm linear memories, buffers) and V8's does not.

**One impl is reset between sweeps.** biome's `Workspace.openFile` retains ~4.5 B of wasm linear
memory per source byte on every call and `closeFile` frees nothing (a genuine upstream leak, not a
cache), and linear memory never shrinks, so `lib/biome.ts` re-instantiates the module once the
sweeps it has run have grown its memory by more than 16 MiB (`RESET_GROWTH_BYTES`), offered in the
untimed slots of the row's process (its `setup` beside the major GC every row gets, after each
warmup sweep, and `on_iteration` between two timed sweeps) at ~10 ms a swap, 0% of any timing. So
the svelte (+30 MB a sweep) and TypeScript (+117 MB) rows start EVERY sweep on a fresh instance,
the css row (+4 MB) every ~4, and a millisecond-sweep `BENCH_LIMIT` row almost never (a 70 MB
instantiation per millisecond sweep out-churns the collector; a probe read a 40x slowdown when the
swap was unconditional). The leak is the engine's own, so a process per row does not remove it: it
grows with every sweep of one pass.

- **Growth rather than a size**, because a grown heap's cost is runtime-dependent. On V8 it is a
  STEP (sweep time flat to at least 974 MB on node; Node's external memory past ~1 GB is where it
  triples — which the TypeScript row's leak reaches inside one pass). On JSC it was a SLOPE only a
  SHARED process showed: bun's svelte row is flat in a bare process, but among prettier-class
  process-mates — how the bench timed a group before every row got its own process — it climbed
  with the buffer's size and fell back at each reset, which is what set the threshold under one
  svelte sweep's growth. `diagnostics/biome_heap_probe.ts` holds the measurements (its `--prelude`
  reproduces the shared process); `lib/biome.ts`'s `RESET_GROWTH_BYTES` the rule, with a TODO to
  re-measure whether an isolated row still needs it that low.
- Every row WARMS in its `setup` (the library warming 0 times and the row carrying the count it
  ran), because the library's warmup loop has neither a clock nor a between-sweeps hook — and this
  row's reset is offered after each warmup sweep. That is the honest footing: every row starts each
  sweep from a settled heap, and biome's is the one a GC cannot settle.

**§Unstable Rows** trips on cleaned cv ≥ 10%, |drift| ≥ 5%, pass spread ≥ 5%, or raw cv ≥ 10% on a row under 30 raw
samples a pass (with hundreds of samples the raw cv is dominated by isolated GC pauses the cleaner rightly
removes — one 80 ms pause among 600 × 8 ms sweeps reads 35% — so there the median drift is the
detector, not the raw cv). ⚠ A longer `BENCH_DURATION` is NOT the answer to an unstable row: a
drifting row's mean keeps moving with n, and at most sample counts the cleaner erases the
disclosure entirely — re-run the runtime, and read the raw fields.

**Null timing is not exclusive to a coverage-only report:** a coverage-only ROW (`rsvelte-fmt`, `markup-fmt-wasm`)
carries null stats inside an otherwise fully-timed perf report, identifiable by
`files_iterated: null` — timed on nothing, rather than on the group's intersection. A consumer
reading `entries[]` as speeds must skip a row with null `ops_per_second`, not treat it as a zero.

**Further fields:**

- top-level `suppressed_noise` — silenced third-party stderr crashes, as `{pattern: count}`.
- top-level `omissions` (perf surface, intersection mode, timed runs — from `version` 16, absent
  elsewhere) — per timed group, what the intersection LEFT OUT: files and BYTES against the group's
  totals, and each row's failures by `PerfOmitCategory`. A file any timed row fails leaves EVERY
  row's timed set, and a file count understates it (a harvested per-collection stylesheet is ONE
  file); a group nothing failed is listed with zeroes, and the `.md` prints the same fact as an
  **Omitted from every row's timed set** line under the group.
- per parse `entries[]` row, a `payload` tier (`report.ts` `PayloadTier`: `drop_in`,
  `drop_in_superset` — the `+locations` rows on Svelte and CSS, a `loc` on every positioned
  object where the oracle's is sparser — `span_only`, `own_shape`, `none`), so a consumer building
  an `Nx` from two rows of a group can say whether their products match. Keyed on the row IN ITS
  GROUP'S LANGUAGE, since `svelte/compiler` is a `loc`-bearing oracle on Svelte and a `loc`-free one
  on CSS; a registry-checked table like `DISPLAY_ORDER` (a parse row untiered in a language it is
  registered in warns at init and publishes `null`).
- top-level `output_digest_ungraded` — files a byte-graded row ACCEPTED whose output the
  byte-parity check could not digest, as `{"<group>/<row>": count}`. The one known cause is a
  pathologically deep AST overflowing V8's recursive `JSON.stringify` (tsc's
  `binderBinaryExpressionStress.ts`); it is the one field recording a measurement the run could NOT
  make, so a growing count is the byte check quietly covering less.
- top-level `variant_parity` — any same-engine pair (two bindings, or one binding under two
  options) whose pre-flight accept sets disagreed. `[]` when healthy: a non-empty list in a
  committed report is a binding-boundary bug surfacing in the diff, EXCEPT the one pair pinned at
  two engine versions on purpose, `oxc-parser` ↔ `oxc-parser-wasm` (§Known Issues), whose entry can
  be an engine change and says so.
- top-level `unavailable` — each optional impl that failed to init, as `{impl, reason, rows}`: the
  ⚠ init line's label, the load error's first line, and the ROW names its absence removed from this
  surface (`[]` on a full machine).

`suppressed_noise`, `variant_parity` and `unavailable` answer escalating questions about the same
surface — noise silenced, a row behaving wrongly, a row NOT THERE — and the last is the one a table
can't ask, since an impl that stops loading takes its column out of every table and the ⚠ init line
lives only in the run's output.

**Three impls can never appear in `unavailable`, because they are REQUIRED**: `canonical` (the
oracle) and tsv's own `native` + `wasm`. A load failure in any of them throws out of
`init_implementations` (`init_required`) instead, and their slots are correspondingly
non-`undefined` in `ImplementationSet` — a broken tree, not a machine coming up short (otherwise a
present-but-unloadable wasm bundle would publish with every `tsv-wasm` row silently gone behind
one ⚠ line). The division of labour with the freshness guard: `check_artifact_freshness` makes a
MISSING artifact fatal; a present-yet-unloadable one surfaces only here. The expected-`unavailable`
set is never tsv on any runtime, so nothing legitimate is refused.

**`rows` is the joinable half, and the reason it exists.** Every other identity the report
publishes is a row name (`entries[].name`, `variant_parity.impl`/`.sibling`, `report.ts`'s
`DISPLAY_ORDER`), so a consumer asking "is this blank cell a load failure?" holds a row name —
which the init LABEL matches for no impl whose label differs from its row (`Biome` vs
`biome-wasm`), and cannot match at all where one impl backs several rows (`native` backs `tsv` and its variants;
`oxc` backs `oxc-parser` and `oxfmt`). `rows` is DERIVED, never mapped: `init_implementations`
keeps each failed impl's constructed-but-uninitialized instance in `complete`, and
`get_defined_rows` asks the one task registry against that set (sound because the gates it
evaluates — `parse_languages`/`format_languages`, `format`/`parse_internal` — are construction-time
facts, not init state). It is SURFACE-scoped for the same reason the disclosures are: a `tsc`
failure costs the perf surface no row, and an empty `rows` says exactly that — the machine is
short while the tables are whole. The composer folds these into `unavailable_by_runtime[].rows`.

Top-level `binary_sizes_absent` names the artifacts the size table reached for and did not find —
the one section whose COMPOSITION varies by machine (a row exists only for a built artifact). A tsv
variant listed there usually just means its optional build task wasn't run; a third-party label
means its package shipped nothing where `binary_sizes.ts` looked; a `js bundle` label means
`deno bundle` failed or was unreachable (`lib/canonical_bundles.ts`); a `<label> (js)` label means
that row's JS (`JS_BUNDLES`) was not sized — a failed bundle, or a tsv row's stale or absent
staged package — so its size is the binary alone. `report.<runtime>.md`
renders coverage/iterated as prose; the per-entry numbers, `suppressed_noise`, `variant_parity`,
`unavailable`, `binary_sizes_absent` and `exit_hangs` are JSON-only (`process_noise` is the md's
**Isolation:** line).

The conformance report's **Excluded here:** / **Added here:** disclosures are authored prose whose
CLAIM is checked: `surface_disclosure_lines` (bench_preflight.ts) throws if the table says a row is excluded
and this surface registers it, or vice versa. The policy itself lives at the `corpus_kind`
conditions in `lib/implementations.ts`, so the check keeps the published sentence from outliving
the code — re-enabling an excluded row without dropping its disclosure fails the run.

- It asks the task REGISTRY (`get_defined_rows`), not the rows a run measured, and asks it at init:
  a corpus filter can empty a whole group, and grading that as policy drift would fail partial runs
  at report time, after their work and with nothing written.
- The registry is asked the **availability-independent** question (`impls.complete`): asked of the
  live set instead, an `excluded` claim passes vacuously whenever the impl merely failed to load,
  so a re-enabled row on a machine whose binding didn't install would publish the stale sentence
  with the guard silent.
- One absence is exempt — an **added** row whose impl never initialized is this machine coming up
  short (already in `unavailable`), so the run warns and drops that line instead of failing.

**Three more registry-checked claims, all warnings.** `report.ts` holds three checked
hand-maintained lists a new impl has to reach, each asked the same availability-independent
question at init (`get_defined_rows`), one direction only (a listed row absent from a surface is
not drift — each surface registers its own subset):

- `DISPLAY_ORDER` — an unlisted row sorts silently to the end of every table
  (`rows_missing_from_display_order`).
- `COMPARISON_SECTIONS` — the Comparisons tables' per-tier opponent lists; an unlisted row gets no
  comparison cell at all (`rows_missing_from_comparisons`, cleared by an entry in
  `COMPARISON_EXCLUSIONS` for a row that belongs in none). Its drift is the quietest — a missing
  cell looks like nothing; rows have been registered, preflighted and timed at full coverage while
  appearing in no comparison. A section's opponents each carry their own fairness note, rendered
  iff that opponent produced a cell, so the prose can't drift from the table either.
- `PARSE_PAYLOAD_TIERS` — a PARSE row untiered in one of its languages publishes `payload: null`
  there (`rows_missing_from_payload_tiers`).

All three WARN rather than throw: an absent row understates a table, where a stale
`SURFACE_DISCLOSURES` sentence asserts something false. One registry check at the same site
THROWS: a coverage-only row with no `COVERAGE_ONLY_REASONS` entry
(`coverage_only_rows_missing_reason`) — the report would otherwise publish an untimed name it
cannot explain, and failing at pre-flight costs nothing where failing at report time would throw
away a finished run.

A **fourth** row list in the same module is deliberately unchecked: the curated payload-matched
lines in `generate_summary_report` (`tsv` vs `oxc-parser`, and the rest). Its
membership is an ARGUMENT — this tsv wire and that opponent emit the same product — not a
completeness claim: most rows have no payload-matched partner and never will, so a guard there
could only be a warning nobody clears. A new impl still has to be considered against it; `swc` and
`postcss` were, and are absent on purpose (docs/benchmarks.md §Fairness caveats).

## Artifact Freshness Guard

The rebuild-skipping tasks (`bench:{deno,node,bun}:run`, `bench:conformance:run`,
`corpus:compare:{format,parse}:run`, `conformance:{svelte-fixtures,ts-fixtures,ts-repo}:run`, and
`smoke`) let you iterate on the harness without paying the wasm-pack cost — at the risk of silently
measuring a binary older than current source. `lib/check_artifact_freshness.ts` guards this:
before a run touches the executed artifacts (the runtime's native binding + WASM bundle — Deno:
FFI + `pkg/all/deno`; Node: N-API + `pkg/all/nodejs`, the pair `check_executed_artifacts` composes
for bench and smoke alike; the corpus tools run no WASM, so they guard
`native_artifact_check('corpus')` alone; under Node a caller that loads a cargo profile's plain addon names the profile, a parameter
rather than a variable, to the guard and the loader alike — `native_artifact_check(profile)` and
`NapiImplementation(napi_library_path(profile))`, which `init_implementations({native_profile})`
pairs — so the two cannot grade and load different files), it compares their mtimes against the crate sources feeding them (plus the workspace
`Cargo.toml` and `Cargo.lock` and `.cargo/config.toml`, so a profile edit, a dependency bump or a
wasm `rustflags` change trips it too — one list,
`newest_workspace_file_mtime`, for this guard and its two siblings) and **aborts (exit 1)** if any
is stale or missing.
The build-first tasks rebuild first, so they pass for free — for a cargo-built artifact because
the build tasks **stamp** it (`npm run build:stamped`, `scripts/cargo_build.ts`): cargo keys
`Cargo.lock` and a manifest by content, so one rewritten to something already built (a version
bump restored and re-applied, a `git reset`, a branch switched away and back) makes the build a
no-op that re-links the cached artifact under its original date, older than the file the guard
compares it to. The stamp dates it at cargo's last confirmation, so the `rebuild:` task a refusal
names always clears it; a bare `cargo build` does not stamp. `BENCH_STALE_OK=1` downgrades a
_stale_ artifact to a `⚠` warning (a _missing_ one stays fatal); see the module doc for why stale
is a hard error by default.

**The profile-guided pair answers to its stamp as well.** An mtime cannot tell a plain library
from a profile-guided one — a plain build copied into the slot is newer than every source — so
the FFI and N-API checks also require `.pgo/bench/stamp.json` (`lib/pgo_bench.ts`) to name the
file's sha256, which `build:bench:pgo` writes only after the pipeline's gates pass. A library
the stamp does not name is refused like a missing one (`BENCH_STALE_OK=1` does not reach it:
the report would publish a plain build as the profile-guided one); as a size-only artifact it
is a warning. Whether `build:bench:pgo` rebuilds is the pipeline's own question, asked by
content: `pgo.ts all --reuse` skips the build and its gates when a hash of everything that can
change the binaries matches the stamp it wrote last (docs/tasks.md §`build:pgo`), a cache it
shares with `npm run build:pgo`.

**Behind the override: the span-only wire is probed at init.** An mtime can only
say an artifact is old, not what it does, and a stale binding whose `parse_<lang>` still
returns the loc-bearing wire would pass it — under
`BENCH_STALE_OK=1` the default parse rows would time it as the span-only wire, and the
`+locations` rows would rebuild `loc` over a tree that already had it. So each tsv
binding's `init()` parses a fixed source per language through the row's own call and
requires the AST to carry no `loc` / `name_loc` and numeric root offsets
(`lib/locations_probe.ts` `assert_binding_emits_span_only`). A failure names the
artifact and its rebuild task and, tsv's bindings being REQUIRED (§Report files), stops
the run before any row is timed.

**The size-only artifacts are graded too, as a warning.** The bench's size table
reports every tsv build from every runtime (the other binding, the subset bundles,
the `ffi-{format,parse}` builds — `lib/tsv_artifacts.ts`, the one table the guard,
the size table and the three LOADERS read, its crate lists from `lib/crate_lists.ts`,
which the build-side skip reads), and nothing
executes those, so a `:run` after a crate edit would silently publish the other
binding's size at an older commit inside a report stamped with this one.
`warn_stale_reported_artifacts` names each stale one before the run (never fatal —
nothing measures them; a missing one is `binary_sizes_absent`'s to record); the
build-first tasks build the whole set, so there it is unreachable. The
executed-vs-size-only split is a PATH comparison, which is sound only because both
sides come from that module's builders: what remains is the two axes a loader owns
(the N-API profile, the wasm-pack target), where a differing path is a real
difference rather than a spelling.

**The staged-package sibling: the npm test `:run` tasks abort too.**
`test:npm[:parse|:all]:run` and `test:napi:npm:run` skip their builds for the same
harness-iteration reason and carry the same trap (a pre-fix `tsv_cli` binary staged in
`crates/tsv_napi/pkg` would be green-tested silently). `scripts/check_staged_freshness.ts`
(imported at the top of both test suites) compares each staged artifact's mtime directly against
the SOURCES that feed it — crate sources for the wasm bundle / addon / CLI binary, the patcher +
staging scripts for generated entries, the shared `cli.js` / `locations.js` for the copies — which
catches both lags at once (a `target/` build behind the sources, and a staged copy behind the
build). Same `BENCH_STALE_OK=1` escape hatch, missing always fatal; the build-first tasks pass for
free.

**The build-side sibling: fresh builds SKIP.** The four wasm-pack bench build tasks
(`build:wasm:deno`, `build:wasm:parse:deno`, `build:wasm:all:deno`,
`build:wasm:all:nodejs`) ride `scripts/run_if_stale.ts`, which skips wasm-pack when
the bundle's `.wasm` is already newer than every source feeding it
(`lib/crate_lists.ts`' `CORE_CRATES` + `WASM_CRATES` — `tsv_wasm` plus the
`tsv_ignore`/`tsv_discover` crates behind its `IgnoreStack` export;
imported, and walked by the guard's own walk (`lib/source_mtime.ts`), so the two sides
can't drift; dev-tooling crates deliberately excluded so
`tsv_debug` edits don't force wasm rebuilds — plus the workspace `Cargo.toml` +
`Cargo.lock` + `.cargo/config.toml` and `package.json`, where those tasks live, so
editing a build task's flags re-triggers it). Rationale: wasm-pack re-runs wasm-opt
(~8–27s per bundle) even when cargo is a fully-cached no-op, so a source-unchanged
`npm run bench` would otherwise pay ~90s of pure wasm-opt. What the check CANNOT see is a
toolchain change (wasm-pack / wasm-opt / rustc upgrade) — after one of those, force
with `TSV_BUILD_FORCE=1`. The publish path never skips: `build:packages` chains
only the `build:npm:*` tasks, which are deliberately unwrapped.

```bash
# After editing a crate, the fast/correct paths:
npm run bench:deno                               # rebuilds, then runs — always fresh
npm run build:bench:pgo && deno task bench:deno:run    # rebuild the PGO pair (minutes), then :run
BENCH_STALE_OK=1 deno task bench:deno:run        # deliberately measure the current (stale) binary
```

## Smoke Test

`deno task smoke` runs a fast sanity check on every formatter and parser (trivial fixed inputs,
non-throwing + non-empty + idempotent), exiting non-zero on any failure — to catch "implementation
totally broken" before the full bench; `corpus_compare_format` is still the real correctness gate.
Runtime-neutral like the bench — `smoke` (Deno), `smoke:node`, `smoke:bun` each load that
runtime's own native + WASM artifacts, so an impl-load break is caught per runtime. Like the `:run`
tasks it skips the rebuild and is freshness-guarded (rebuild with `npm run build:bench`, or
`BENCH_STALE_OK=1`).

## Corpus

One tagged entry list (`lib/corpus.ts` `corpus_entries()`, paths relative to the project root).
Every entry is `{path|files_from, tier, extensions?, skip?, conformance?, optional?, hint?}` with a tier of `benched`,
`gated`, `live`, `prettier_fixture`, or `suite`, and each consumer selects a **view**. A tier
names which views an entry reaches, never who wrote it: authorship is each collection's manifest
`origin` (`own` | `third_party`). The snapshot's entries are DERIVED: `COLLECTIONS` places each
`../corpora` collection by name and says only whether the bench measures it (`perf: true` or
`false` — placed means gated either way; a bench-only slice is narrowed in the snapshot's manifest;
an `own` collection is never benched, a rule the catalog refuses to break), and its entries are one per `subpath`
the snapshot's own `manifest.json` names for it — so an upstream's layout is spelled once, in the
recipe — each `benched` or `gated` by that placement. The `live` working trees derive the same
way, from the `own` collections. Extensions: `.svelte`, the JS/TS family `tsv format`
discovers (`.ts`/`.mts`/`.cts`/`.js`/`.mjs`/`.cjs`, all parsed as TypeScript on the perf surface; the
conformance surface hands the JS extensions to the parsers with a JS mode as JS), `.css`, `.html`
(treated as Svelte; only loaded by entries that opt in). The loader's family is `tsv format`'s on
purpose: a file the product formats is a file the gates grade (the prettier JS/TS suites
contribute `.mjs`/`.cjs`/`.mts`/`.cts` files that way).

**The real code is a pinned snapshot.** `benched` + `gated` read the `../corpora`
checkout (`fuzdev/corpora`): one collection per upstream repo — the author's dev repos (zzz,
fuz\_\*, gro, the personal sites), the framework source (kit, svelte, the svelte.dev subpaths) and
the third-party Svelte libraries, tools and CSS frameworks (flowbite-svelte, layerchart, layercake,
svelte-ux, svelte-maplibre, language-tools, bits-ui, shadcn-svelte, skeleton, xyflow, threlte,
runed, daisyui, open-props) and neutral TypeScript other formatter benchmarks compare on
(TypeScript's `parser.ts`, Storybook, Continue) — every collection vendored at a commit its `manifest.json`
names, the whole `collections/` tree pinned by its git tree id in `GATE_CHECKOUT_IDS['../corpora']`
(verified by `pins:audit:checkouts` — the tree, not the commit, so a tooling or doc commit in the
snapshot repo moves no pin here). So every tier a bench or gate view holds is version-pinned,
**every count pin gates over the whole view**, and the report carries the one commit that
reproduces the corpus (`corpus_snapshot`) beside each source's upstream link. The working trees,
whose churn would make an aggregate pin a re-pin treadmill, survive as the `live` tier, in the
`robustness` view only and only as a diff against the snapshot (below). **SAFETY (content loss)
gates over every file.**

- **`perf`** — `benched`, all real code, and all of it third-party (each benched collection one of
  manifest `origin: third_party`): upstream framework source (kit, svelte, and the svelte.dev subpaths),
  third-party Svelte libraries and tools (flowbite-svelte's `src/lib`, layerchart, layercake,
  svelte-ux, svelte-maplibre, language-tools, bits-ui, shadcn-svelte, skeleton, xyflow, threlte,
  runed), CSS frameworks (daisyui, open-props) and neutral TypeScript (TypeScript's `parser.ts`,
  Storybook, Continue). The author's own collections (zzz, the fuz ecosystem, gro, svelte-docinfo,
  tsv.fuz.dev, the personal sites and apps) are `gated`, not `benched`: they are held out as the
  training input for profile-guided native builds, so no published number is measured over a
  binary's own training input ([docs/benchmarks.md §Fairness caveats](../../docs/benchmarks.md#fairness-caveats),
  the PGO policy's disjoint training corpus), and they stay in the `gates` and `robustness` views, where the correctness gates
  and sweeps still read them. Each group times ONE mixed set; the report discloses its composition
  by manifest `origin` (`corpus_by_origin`, the **By origin:** line).
  NOT a `gated` collection (an `own` one, or a third-party one placed off the bench while its
  triage is pending): the every-file invariant below is unmeasured over it. `.d.ts` files are IN
  scope (the product formats them; declaration-heavy shapes carry real divergence signal), and the curated entries skip the `/build/`+`/dist/`
  build-output pruning (a `build/` segment inside a reviewed `src/` tree is real source, e.g.
  kit's `src/exports/vite/build/`; `DirectoryLoader`'s arbitrary-path scans still prune both). The
  CSS set additionally carries the `svelte_styles` per-collection concats harvested from those
  collections' `<style>` blocks. Nothing is pruned at load time: the snapshot's manifest already
  leaves each upstream's test-fixture subtrees behind, and `*.test.ts` files stay — tests are real
  code. This is what `npm run bench` measures. **This framing is the source of truth for the
  public benchmark page's "What's measured" prose — keep them in sync.**

  **Every in-scope tool must process every file**, because it's code that ships: after the perf
  pre-flight, `bench_preflight.ts` HARD-FAILS on any per-file failure not excused by `lib/perf_omit.ts`
  (`PERF_OMITS` — kept minimal, each entry typed by why the tool fails: a rival's own limit on
  declaration-file syntax (acorn-typescript has no `.d.ts` mode), syntax it does not implement
  (biome's experimental HTML path on real Svelte), the bench's synthetic `file.ts` name, a harvest
  artifact — and never a failure of tsv's own, which `perf_omit_test.ts` pins by the rows an entry
  can reach as well as by its label). A silent skip would let coverage quietly erode; that
  invariant is what makes the perf/conformance split meaningful.

  - The list is a **RATCHET**, graded in both directions: a full-corpus run also fails on an entry
    that excused NOTHING, the ledger-freshness discipline `lib/fixtures_gate.ts` applies to its
    sanction / known-gap lists — so a tolerance can't outlive the failure it was written for.
  - The entries must be **DISJOINT**, checked on any run (not just a full one) because the overlap
    is OBSERVED rather than inferred: a failure two entries both claim fails, since neither is then
    the entry that describes it. That check makes the staleness direction trustworthy — a
    first-match reading credits only the earlier of an overlapping pair, and the shadowed entry then
    reports as stale while its failure is live (every match is credited, so the misreport is
    unreachable either way). Structural disjointness is not checkable at all: both predicates are
    substring tests, so for any two entries some string contains both fragments. An entry written
    too BROADLY without reaching another's failure is caught by nothing: it stays used on its
    original failure and goes on absorbing whatever arrives beneath it, so keeping each `path`
    narrow enough to name one file stays the author's job.
  - Staleness is asked only where the run could have exercised the entry, along two axes — the
    FILES (`BENCH_LIMIT` / `BENCH_FILTER` / `BENCH_ALLOW_MISSING` withhold the very files an entry
    is about, so only a full run grades that half) and the TASK (every alternative impl is
    optional, and one that fails to load registers no task at all, so on that machine its entries
    are unasked rather than stale).
- **`gates`** — `benched` + `gated` + `prettier_fixture`: the perf view, plus the `gated`
  collections (the author's own, and any third-party one placed for its breadth while its bench
  triage is pending), plus
  Prettier's `tests/format/{typescript,js,css,html}` suites and prettier-plugin-svelte's `test/`
  (`.html` treated as Svelte, files with a companion `options.json` skipped) — deliberately tricky
  edge cases. Every file comes from a pinned checkout, so the count pins gate over the whole view.
  The correctness gates (`corpus:compare:*` `--all`, `skip_triage`, `wasm_json_probe`) keep this
  scope, since their sanction lists and documented-divergence coverage were reviewed against it.
  The `CorpusLoader` view is required at every construction site — the view decides what a number
  or gate verdict means, so there's no implicit default to inherit by accident.
- **`conformance`** — the hard parse cases only: the `prettier_fixture` suites (less what
  Prettier's own harness marks invalid — the validity filter below) + the parse-conformance `suite`
  entries — Svelte's compiler tests (with the gate-aligned skips: `_`-prefixed segments,
  `migrate/`, `output.svelte` snapshots), the wpt-css harvest cache, the test262 graded-positive
  path list (a `files_from` entry), and the **tsc-corpus** valid list (another `files_from`, from
  `harvest_ts_repo.ts`). Deliberately **excludes every snapshot tier**, so the conformance
  coverage surface and the perf corpus are mutually exclusive: perf is the "every in-scope tool
  must fully process it" corpus, conformance is where sub-100% coverage is the metric. This is what
  `npm run bench:conformance` measures.

  **The tsc corpus (`ts_repo_files.json`) is the TypeScript-specific set.** Without it the
  `parse/typescript` group is ~95% test262 — ECMAScript — with prettier's format fixtures as its
  only TS, so a TS parse gap moved the headline by tenths of a point.
  `../typescript/tests/cases/{conformance,compiler}` is the language's own corpus, and already a
  release-required, commit-pinned checkout here (the `conformance:ts-repo` gate reads its
  baselines). Its **validity filter is tsc itself** — the `typescript` npm package's parser plus
  tsc's `.errors.txt` baselines, both required to call a file well-formed — which keeps the filter
  tool-neutral the way test262's own metadata does for that entry. Unlike test262 it is NOT
  goal-tagged — tsc's module-vs-script reading is semantic and never gates syntax, so handing it to
  parsers that take `sourceType` as a grammar switch costs tsv far more files it and tsc both accept
  than it wins back. Full rules, the measurement, and why the two validity readings must AGREE:
  `harvest_ts_repo.ts`.

  **Prettier-suite validity filter (conformance view only).** Prettier's
  `tests/format/{typescript,js,css,html}` are formatter fixtures, and the raw walk carries three
  kinds of file no parser can accept: the runner's own markers (`<<<PRETTIER_RANGE_START>>>` in
  every `range/` fixture, `<|>` in the cursor ones — stripped by Prettier before formatting, so the
  bytes on disk are valid for nothing), front matter (`css/yaml/`, a Prettier feature over the host
  language), and the fixtures Prettier itself records as rejected by every standards parser it
  verifies against — Babel-only proposals (`do/`, `pipeline-operator/`, `discard-binding/`, …) and
  deliberate error cases, declared per file in each directory's `format.test.js` `errors` option.
  Counted raw, the JS suite read as 77–85% across the whole field, with the real gaps buried in the
  deltas. So the conformance view drops all three, reading Prettier's own verdicts rather than any
  parser's (`lib/prettier_fixtures.ts`): the markers by content; front matter by Prettier's own
  `getFrontMatter` rule — an opening AND a closing fence, and only in the CSS and HTML suites, the
  languages whose parsers lift it; and the verdicts by evaluating the spec files — Prettier's
  `get-parsers.js` implicit verify parsers, `shouldThrowOnFormat` and `isErrorTest` mirrored, a
  declared error counted even for a parser the directory never runs, and a spec the reader can't
  bind fails the load rather than grading as "no verdict". It also drops the spec files
  themselves, which Prettier's own `getFiles` never treats as fixtures — harness JS, and in the CSS
  and TypeScript suites the only JS-language files there were, lifting every parser's rate alike. A
  fixture that some spec-grammar parser (typescript, acorn, espree, meriyah, oxc, oxc-ts, css) is
  expected to accept stays — Prettier's line, not ecma262's, since oxc and meriyah take some
  stage-3 syntax — and Prettier verifies with lenient parser options (acorn's
  `allowReturnOutsideFunction`, babel's `allowNewTargetOutsideFunction`, …), so a few kept JS
  fixtures are no strict ECMAScript (named in `prettier_fixtures.ts`). Two more readings are
  Prettier's own rather than any parser's:

  - **JSX in a `.js` fixture is out of SCOPE**, not invalid: Prettier's parsers all take it, but
    every parser on the coverage surface runs with JSX off, where all of them reject it alike, so
    the files Prettier's babel parser reads as JSX carry no signal and leave the way the
    `jsx/` suite and the compiler's `.tsx` cases do (`bench:harvest:prettier-jsx` →
    `.cache/prettier_jsx_files.json`, an exclusion cache consumed like the svelte-rejects one,
    pinned by `PRETTIER_JSX_PIN`).
  - **The JS and TypeScript suites are read at the GOAL their runner reads them**, approximately:
    Prettier's acorn / espree / meriyah / oxc parsers, and its typescript / oxc-ts ones, try
    `sourceType: "module"` then `"commonjs"` (babel reads module-only, leniently), so both entries'
    `conformance` reading sets `runner_goal`: the preflight retries a module-goal reject at Script,
    the nearest goal every parser here takes (`SourceFile.goal_fallback`), and a file whose
    extension names its goal (`.mjs` / `.mts` module, `.cjs` / `.cts` commonjs) is read at that goal
    alone, as Prettier's parsers read it (`read_at_runner_goal`). A sloppy-only fixture (`with`, a
    legacy octal, `let` as a name) then counts for every goal-taking parser as it already did for
    `tsc`, which has no goal input. The retry can only add files (a tool the goal does not reach
    rejects twice), and each per-source cell reports how many it added (`script_only`, "N at
    script" in the markdown), so a module-goal-only shortfall stays visible.

  The `gates` view keeps the raw suites — its sanction lists were reviewed against them.

  **Canonical-reject exclusion (Svelte only, conformance view only).** The suite bundles
  deliberately-invalid fixtures (svelte's own `compiler-errors/`, `loose-*` error-tolerant
  fixtures, preprocess inputs) plus non-Svelte HTML (prettier's `tests/format/html`), so a raw
  parse-**coverage** number scores those intentional rejects as failures — and makes tsv's
  *higher* coverage read as superiority when it's really tsv's deferred-early-error
  *permissiveness*. So the conformance view excludes the Svelte files `svelte/compiler` rejects
  (the `svelte_parse_rejects.json` cache, loaded by `CorpusLoader` only when
  `view === 'conformance'`). Coverage then measures fidelity on *valid* Svelte: svelte/compiler →
  100% (it's the oracle), tsv → 100% (the svelte-fixtures gate's `KNOWN_GAPS` is empty; a new
  drop-in gap would read as sub-100% here and get tracked there). **Svelte only** —
  svelte/compiler is the parser tsv is a strict drop-in *for*; `acorn-typescript` **trails**
  modern TS/JS (its rejects include valid code tsv correctly parses) and `parseCss` is lenient, so
  neither is a validity oracle and TS/CSS get no reject cache. The cache is machine-local +
  regenerable (gitignored). The LOADER fails open on an absent cache (the un-filtered corpus,
  disclosed in the load log) — most of its graders are untouched by it — but the coverage run that
  publishes refuses: an absent cache unless `BENCH_ALLOW_MISSING=1`, and a cache whose size is not
  its exact pin always (`enforce_exclusion_caches`, both caches alike). The report records each
  applied cache's size, `null` when absent (`exclusion_caches`). The **`gates` view is untouched**,
  so `corpus:compare:*` / `skip_triage` still see the error fixtures they need.
- **`robustness`** — the WHOLE snapshot + the `svelte_styles` cache + the **live diff**, for the
  real-code robustness sweeps (`audit:corpus`, `idempotency:sweep`). Nothing here is counted or
  pinned.
  - The snapshot is read as one ROOT (`corpus_snapshot_dir`: every collection `../corpora`
    vendors, placed or not — a sweep grades an invariant, not a pinned count, so a
    collection waiting on its triage is swept before it is placed, and one seed beats one per
    subpath); the cache is the one `benched` entry outside that root.
  - The live diff is the files of the `own` repos' working trees (`../zzz/src`, …, one tree per
    manifest subpath) whose bytes differ from, or are absent in, their collection, minus the
    manifest's `exclude` prefixes and minus what git ignores there (`git ls-files -o -i
    --exclude-standard` per tree: a `*.local.ts` scratch file is absent from a git-object snapshot
    by construction, not new code). The working trees are where new syntax shows up before any
    snapshot refresh does, and a content-loss or panic finding is a bug wherever it occurs — but a
    file the snapshot already holds byte-for-byte has already been swept, so the tier is a diff
    (measured a day after vendoring: the whole trees were thousands of files for about two dozen that
    differed, many of the rest fixtures the manifest excludes — nearly doubling each leg).
  - `TIERS_BY_VIEW.robustness` still declares `benched` + `gated` + `live`: the
    tiers contribute only what lies outside the root (the cache) and the diff, and the `live` seat
    is what makes the loader refuse the view whole and `corpus_present_dirs_for_tiers` refuse it as
    directories. Two directory seeds plus the live file list (`corpus_robustness_seeds`) — so the
    ARG_MAX exposure of handing files as argv is the diff's alone (small); the `live` entries are
    `optional` (whichever repos this machine has cloned).

**Missing entries fail fast** — the loader checks every entry up front and throws listing the
missing paths, so a partial checkout can't silently shrink a perf number or let a correctness gate
pass while grading less than it claims. The exceptions: the derived harvest caches are `optional`
(warn-and-skip — wpt/test262/ts-repo because their source checkouts are legitimately
machine-dependent, matching those harvests' `--if-present` posture; svelte_styles because it's
generated from the always-required snapshot and just may not have been harvested yet), so are the
`live` working trees, and `BENCH_ALLOW_MISSING=1` opts the bench into a partial corpus explicitly.
Reports carry `corpus_sources` so any tolerated gap is disclosed rather than invisible.

Which absence is fatal is `MissingEntryPolicy`, picked per construction site rather
than left to a boolean, because there are three answers and not two: `'fail'` (the
default above), `'tolerate'` (`BENCH_ALLOW_MISSING`), and `{ complete_for: <language> }`
— the posture a run grading an exact count needs. That last one is STRICTER than
`'fail'` on the `optional` entries (a pin over a corpus one harvest short is not a
smaller measurement, it is a wrong one) and LOOSER on the required entries that hold
none of its language, and neither boolean substitutes for it in either direction.
Callers that grade a pin should take it through `load_pinned_language_corpus` rather
than picking it by hand — see §Harvests.

## Architecture

```
benches/js/
├── package.json           # npm dep source of truth (both runtimes); install_deps drives it
├── rsvelte.oxfmtrc.json   # the two rsvelte-fmt options with no CLI flag (quotes, trailing
│                          # commas); passed with `--config`. NOT named `.oxfmtrc.json` — that
│                          # exact name is what oxfmt/rsvelte-fmt discover by walking up, so a
│                          # real one here would reach into every oxfmt-backed row
├── package-lock.json      # npm lock (committed for reproducibility)
├── deno.json              # nodeModulesDir: manual + lock: false + exclude (npm from package.json)
├── install_deps.ts        # `bench:install`: npm install + force-fetch the oxc wasi binding
├── harvest_test262.ts     # `bench:harvest:test262`: graded positives + parse negatives → .cache (Node,
│                          # its root in `roots/`)
├── harvest_ts_repo.ts     # `bench:harvest:ts-repo`: the tsc corpus's valid + rejects lists →
│                          # .cache (Node, its root in `roots/`; tsc itself is the validity oracle)
├── bench.ts               # Benchmark entry point (runtime-neutral): the ORCHESTRATOR — starts the
│                          # pre-flight process and one process per timed row per pass, pools
│                          # the timings, writes the report (§Process model)
├── bench_preflight.ts     # The run's pre-flight process: corpus + every impl, per-file accept
│                          # sets, the run's standing grades, the timed file sets + snapshot
├── bench_row.ts           # One pass of one timed row, in a process holding that row's engine alone
├── bench_compile.ts       # `bench:compile`'s orchestrator: Svelte's compiler stock vs with tsv's parse
│                          # swapped in, timed through bench_row.ts (§Compile bench)
├── bench_compile_preflight.ts # Its pre-flight process: both sides + the perf view's .svelte files,
│                          # each group's intersected file set, dropped files and output parity
├── conformance.ts         # Single-process pre-release aggregate driver: every leg, one
│                          # module cache
├── smoke.ts               # Smoke test for formatters and parsers (runtime-neutral)
├── strip_fixtures.ts      # `strip:fixtures:oracle` / `:update`: the type-strip fixtures' oracle side — expected
│                          # outputs from ts-blank-space, cross-checked against Node's module.stripTypeScriptTypes
│                          # (Node-only; tests/fixtures_strip/README.md)
├── compile_via_tsv.ts     # `compile:via-tsv`: tsv's AST through Svelte's own compiler — stock vs
│                          # tsv's parse swapped in, client and server; differing JS graded by one
│                          # `tsv_debug compile_parity --stdin` process (Node, its root in `roots/`;
│                          # verdicts in lib/compile_via_tsv_grade.ts; ../../docs/compile_tooling.md)
├── strip_corpus.ts        # `strip:corpus`: tsv_ts::strip vs ts-blank-space over the snapshot's TypeScript, tsv's
│                          # side from one `tsv_debug strip --stdin` process (Node, its root in `roots/`;
│                          # ../../docs/audits.md)
├── tape_corpus.ts         # `tape:corpus`: check:tape's grades over the snapshot, tsv's side from one
│                          # `tsv_debug tape --stdin` process (Node, its root in `roots/`; ../../docs/audits.md)
├── tape_bench.ts          # `tape:bench`: the generated tape decoder vs JSON.parse, warm and cold, at the
│                          # full shape-list size (Node, its root in `roots/`; ../../docs/tape_format.md)
├── transfer_split.ts      # `transfer:split`: a TS parse call's native side vs its object building, for tsv,
│                          # yuku and oxc-parser's raw transfer, each row's call beside the package's nearest
│                          # call that builds nothing (Node, its root in `roots/`; ../../docs/benchmarks.md
│                          # §Fairness caveats)
├── imports_corpus.ts      # `imports:corpus`: parse_imports vs oxc-parser's module record over the snapshot's
│                          # JS/TS and Svelte, every model difference a named normalization; tsv's side from
│                          # one `tsv_debug imports --stdin` process (Node, its root in `roots/`;
│                          # ../../docs/audits.md)
├── roots/                 # The Node entries over gro's host modules, each binding a library above it
│                          # (`strip_corpus.ts`, `imports_corpus.ts`, `tape_corpus.ts`, `tape_bench.ts`,
│                          # `transfer_split.ts`,
│                          # `divergence_audit.ts`,
│                          # `compose_reports.ts`, `corpus_stats.ts`, the comparison tools and the
│                          # `conformance` driver, and `skip_triage`, whose shared bindings are
│                          # `compare_deps.ts`, the over-acceptance tools, whose full engine set is
│                          # `graded_implementations.ts`, the other diagnostics, whose WASM
│                          # glue loader is `wasm_glue.ts`, the harvests, whose shared bindings
│                          # are `harvest_deps.ts`, and the two corpus sweeps); typechecked by `tsconfig.bench.json` but those whose
│                          # closure reaches `lib/ffi.ts` or a bench package's untyped module,
│                          # which `typecheck:js`' `deno check` covers, and those needing no bench
│                          # package by `tsconfig.scripts.json` too
├── compose_reports.ts     # Fold report.{deno,node,bun}.json → combined report.{json,md}
├── idempotency_sweep.ts   # F1 sweep over the `robustness` view (drives tsv_debug `fuzz --iterations 0`;
│                          # Node, its root in `roots/`)
├── corpus_audit.ts        # `audit:corpus`: the pure-Rust content-loss / robustness legs over
│                          # real code (§Gate map; Node, its root in `roots/`)
├── corpus_compare_format.ts  # Formatting comparison vs prettier (Node, its root in `roots/`)
├── corpus_compare_parse.ts   # Parse/AST comparison vs canonical parsers (Node, its root in `roots/`)
├── divergence_audit.ts    # Divergence audit (Node, its root in `roots/`)
├── diagnostics/           # diagnostic scripts — see §Diagnostic scripts
├── size_bundles/          # Entry modules for the canonical toolchain's size rows (parse / format /
│                          # all; lib/canonical_bundles.ts) and each row's JS (`js_*`;
│                          # lib/binary_sizes.ts `JS_BUNDLES`) — bundled and sized, never executed
├── results/baseline.json  # Saved baseline for regression detection (gitignored)
└── lib/
    ├── binary_sizes.ts    # Binary/WASM size collection and reporting
    ├── biome.ts           # Biome WASM wrapper (Svelte, TypeScript, CSS)
    ├── canonical.ts       # Prettier + Svelte parser wrappers
    ├── canonical_bundles.ts # The canonical toolchain's SIZE rows: minified JS bundles of prettier + the
    │                      # canonical parsers, built by `deno bundle` at collection time (the one
    │                      # synthesized row family — ../../docs/benchmarks.md §Binary size reporting)
    ├── check_artifact_freshness.ts # Native/WASM artifact staleness guard (§Artifact Freshness Guard)
    ├── check_node_modules.ts # node_modules preflight: exists + every exact pin (and every `force_installed` pin) matches installed
    ├── compare_cli.ts     # Shared scaffolding for the comparison tools; their engines as types
    ├── compare_engines.ts # Loads the comparison tools' engines: the N-API addon at `corpus`, the oracles
    ├── corpus.ts          # CorpusLoader + DirectoryLoader (load/stream; node: builtins) + the
    │                      # missing-entry policy every caller picks (`MissingEntryPolicy`) and the
    │                      # pinned-count front door that picks it for you (`load_pinned_language_corpus`)
    ├── corpora.ts         # The ../corpora snapshot: its paths (one spelling) and collection-path
    │                      # splitting (import-free)
    ├── corpora_manifest.ts # The snapshot's manifest reader (node: builtins only)
    ├── corpus_repos.ts    # Per-source repo origin + commit — the manifest's upstream for a snapshot
    │                      # collection, git-detected for any other checkout — so the report's
    │                      # source links pin to the measured code
    ├── crate_lists.ts     # The crate lists (`CORE_CRATES`, `WASM_CRATES`), import-free, read by the
    │                      # guards, the artifact table and run_if_stale
    ├── diff.ts            # Line-based diff utilities (LCS algorithm)
    ├── diff_path.ts       # `get_at_path`: a diff's concrete path back to the canonical node it
    │                      # names (the parse matchers and the loc tolerance rows both read it)
    ├── dprint.ts          # dprint WASM wrapper (TypeScript/JS only; the engine `deno fmt` runs)
    ├── error_text.ts      # `first_line`: a thrown value's message, first line only (node-modules-free)
    ├── ffi.ts             # Deno.dlopen bindings (NativeImplementation — Deno native)
    ├── fixture_documents.ts # The parse claims a fixture tree commits — what `corpus:compare:parse
    │                      # --fixtures` grades (node-modules-free)
    ├── fixtures_gate.ts   # Shared per-language parse-conformance gate engine
    ├── listing_order.ts   # `readdir`'s order (code point), for a directory listed through a handle
    ├── format_config_probe.ts # Behavioral "did the pinned layout config LAND" check —
    │                      # one probe source + grading arm PER LANGUAGE, shared by prettier
    │                      # (the baseline) and every format impl (biome, oxfmt, dprint,
    │                      # malva, markup_fmt); unit-tested by format_config_probe_test.ts
    ├── gate_counts.ts     # Pinned gate counts — see ../../docs/gate_counts.md
    ├── corpus_pins.ts     # The corpus gates' per-source pins: grammar, tally, grade/--update over
    │                      # the generated corpus_{format,parse}_pins.txt beside it (node-modules-free,
    │                      # unit-tested by corpus_pins_test.ts)
    ├── harvest_stamp.ts   # Harvest freshness stamps (checkout ids + pins + view entry lists), over the
    │                      # caller's `git` and file handles
    ├── harvest_stamp_table.ts # The HARVEST_STAMPS table, data alone (Bun's bench, the doctor, and the harvests read it)
    ├── implementations.ts # Implementation registry (branches native FFI vs N-API by runtime)
    ├── bench_child.ts     # The orchestrator's spawn: one child at a time, blocking, its outcome
    │                      # classified; the ONE home of the bench's Deno child permissions
    ├── bench_config.ts    # The run's environment-derived configuration (`BENCH_*`), shared by
    │                      # the orchestrator and the pre-flight process
    ├── bench_plan.ts      # The pass arithmetic: the order each pass takes a group's rows in, and
    │                      # pooling a row's passes (spread, within-pass drift, process noise) —
    │                      # node-modules-free, unit-tested by bench_plan_test.ts
    ├── bench_pool.ts      # A row's passes pooled into its published statistic (`clean_pass`,
    │                      # `pooled_stats`), shared by bench.ts and bench_compile.ts
    ├── bench_protocol.ts  # What the run's processes hand each other: the specs, the pre-flight
    │                      # snapshot, a row's result
    ├── bench_sweep.ts     # Shared by the two processes that RUN impls: the stderr noise filter
    │                      # and the empty-output verdict
    ├── loc_cross_grade.ts # The `loc` cross-grade: tsv's loc wire vs the shipped `locations.js`
    │                      # reconstruction of its span-only wire (node-modules-free; shared by
    │                      # `scripts/check_loc.ts` and corpus_compare_parse's definition check)
    ├── loc_tolerance.ts   # The loc arm's tolerance rows — Svelte's own `loc` departures from
    │                      # the definition, recognized by structure (any other fails the run) —
    │                      # and its pinned superset kinds; mutation-tested by loc_tolerance_test.ts
    ├── loc_wire_client.ts # The loc arm's loc-bearing wire, asked of one `tsv_debug loc_wires
    │                      # --stdin` process (`tsv_debug_server.ts`; per-request panic catching)
    │                      # — the wire no binding ships
    ├── locations_probe.ts # Behavioral "is the parse wire still SPAN-ONLY" check, asked at each
    │                      # tsv binding's init: no `loc` / `name_loc`, numeric root offsets, so
    │                      # a binding still emitting `loc` can't be timed as the span-only
    │                      # default; unit-tested by locations_probe_test.ts
    ├── tape_probe.ts      # Behavioral "does the parse run through the TAPE" check, asked at each
    │                      # tsv binding's init: the published table's routing (an untimed twin,
    │                      # pre-flight only), the row's tree equal to the C FFI's JSON wire's
    │                      # with key order, a stale tape named with its artifact; unit-tested by
    │                      # tape_probe_test.ts
    ├── malva.ts           # malva WASM wrapper (CSS only; dprint's CSS plugin, shared formatter host)
    ├── markup.ts          # markup_fmt WASM wrapper (Svelte only; dprint's Svelte plugin composed with
    │                      # the dprint + malva plugins in one host context; COVERAGE-ONLY, never timed)
    ├── napi.ts            # process.dlopen bindings (NapiImplementation — Node/Bun native)
    ├── oxc.ts             # OXC native wrappers (oxc-parser + oxfmt)
    ├── oxc_raw.ts         # oxc-parser over raw transfer (`oxc-parser-raw`; native only, eager, byte-graded vs `oxc-parser`)
    ├── oxc_wasm.ts        # OXC WASM wrapper (oxc-parser via wasm32-wasi; per-runtime entry)
    ├── oracle_dialect.ts  # The oracles' two module dialects read as tsv's one import/export shape —
    │                      # the compare-time normalizer `diff_asts` and `check:ast-types` apply
    │                      # (twin of tsv_debug's `oracle_dialect`; unit-tested by oracle_dialect_test.ts)
    ├── parse_diff.ts      # The parse-comparison diff engine (`diff_asts`): raw deep diff, then
    │                      # classification at the reporting layer (shared by corpus_compare_parse
    │                      # and fixtures_gate; node-modules-free, unit-tested by parse_diff_test.ts)
    ├── parse_divergences.ts # The documented parse divergences (`DOCUMENTED_MATCHERS`, each naming
    │                      # its conformance_svelte.md / conformance_svelte_ts.md section); unit-tested by
    │                      # parse_divergences_test.ts
    ├── parse_sanctions.ts # Shared parse-parity vocabulary: Sanction (keep) + KnownGap (fix)
    ├── pgo_bench.ts       # The bench's profile-guided native pair: where `build:bench:pgo` stages it,
    │                      # the stamp naming its bytes, profiles and training (what the freshness
    │                      # guard requires and the report's `native_build` discloses)
    ├── perf_omit.ts       # PERF_OMITS — the only excused per-file failures on the perf view, each
    │                      # typed by WHY the tool fails (`category`) — plus the per-group
    │                      # omissions summary the report publishes
    │                      # (unit-tested by perf_omit_test.ts, which also pins that no entry
    │                      # tolerates a failure of tsv's own)
    ├── postcss.ts         # postcss wrapper (parse-only, CSS — the parser behind prettier's CSS printer)
    ├── preflight_sweep.ts # One row's untimed pre-flight sweep: its accepts, skips, and tsv's
    │                      # crashes, apart from both (unit-tested by preflight_sweep_test.ts)
    ├── prettier_fixtures.ts # What Prettier's own suites call valid — harness markers, front matter,
    │                      # and each directory's `format.test.js` verdicts, the conformance view's
    │                      # filter over the Prettier suites (unit-tested by prettier_fixtures_test.ts)
    ├── prettier_cache.ts  # Content-addressed prettier-output cache for the format comparison
    ├── strip_oracle.ts    # The type strip's oracle side: ts-blank-space's output and refusals in tsv's terms
    │                      # (the terminator-fold derivation) + the oxc JS-validity guard — shared by
    │                      # strip_fixtures.ts and strip_corpus.ts
    ├── span_only.ts       # How the parse comparisons serialize a canonical AST: the BigInt
    │                      # replacer, and the span-only one that strips `loc` / `name_loc`
    │                      # (shared by corpus_compare_parse and fixtures_gate)
    ├── reject_probe.ts    # Behavioral "is a rejection still REPORTED" check, asked at every
    │                      # wrapper's init: tsv's three front-ends (FFI decides by the `out_status`
    │                      # word, so a misread status would fabricate 100% coverage; an
    │                      # UNWRITTEN one is caught by ffi.ts's per-call sentinel instead) and
    │                      # every third-party wrapper that decides success by the absence of a
    │                      # throw. Also the `PRETTIER_DEBUG` switch that stops the svelte plugin
    │                      # echoing a block it could not format
    ├── reject_sets.ts     # The conformance report's must-reject sets (test262 parse negatives, tsc
    │                      # corpus rejects): loaded apart from `CorpusLoader`, graded by the reject pass
    ├── report.ts          # Summary report generation
    ├── rsvelte.ts         # rsvelte-fmt wrapper (Svelte only; COVERAGE-ONLY, never timed)
    ├── rsvelte_parse.ts   # rsvelte PARSE wrapper (N-API addon — a DIFFERENT package from rsvelte.ts,
    │                      # and unlike it in-process, so it IS timed; 2 rows on parse/svelte)
    ├── runtime.ts         # Cross-runtime helpers: current_runtime / os / arch normalizers, plus the
    │                      # artifact-naming pair every loader AND guard shares — native_library_filename
    │                      # and wasm_target (the pkg/<variant>/<target>/ segment)
    ├── source_mtime.ts    # The newest-source walk every mtime guard dates an artifact by, over a
    │                      # reader each side binds (node:fs here, an fs handle in run_if_stale); a
    │                      # missing path counts as absent, an unreadable one throws naming it
    │                      # (unit-tested by source_mtime_test.ts)
    ├── svelte_compile.ts  # The compile bench's groups, rows, intersection and row loader
    │                      # (§Compile bench; unit-tested by svelte_compile_test.ts)
    ├── svelte_swap.ts     # The Svelte parse swap: the module hook that runs Svelte's own compiler
    │                      # with tsv's parse, its state and version guard (`compile:via-tsv`,
    │                      # `bench:compile`; unit-tested by svelte_swap_test.ts)
    ├── svelte_swap_parse.js   # The swap's override of `phases/1-parse/index.js` and the adapter
    ├── svelte_swap_adapter.js # (tsv's public AST → Svelte's internal one) — both SERVED inside the
    │                      # patched Svelte, never imported from here, so out of `deno check`
    ├── swc.ts             # swc wrapper (parse-only, TS/JS; both surfaces — goal axis is `isModule`)
    ├── text_lines.ts      # `lines_of`: a byte stream's lines, linear in its length — the NDJSON
    │                      # reader `tsv_debug_server.ts` and `scripts/check_loc.ts` share
    ├── ts_repo.ts         # Shared `../typescript`-corpus vocabulary: discovery, the `@filename`
    │                      # unit split (tsc's own harness rule), and the baseline key/grammar-code
    │                      # rules (the ts-repo GATE and the harvest both read it, so they can't
    │                      # drift on what a parse unit is or what tsc's baselines say; they scope
    │                      # themselves along two DECLARED axes — root + DeclarationPolicy)
    ├── tsc.ts             # tsc wrapper (parse-only, conformance surface only) + the shared
    │                      # `typescript` loader and parse call the harvest reuses
    ├── tsv_debug_server.ts # One long-lived `tsv_debug <command> --stdin` process asked one NDJSON
    │                      # request at a time — the client `loc_wire_client.ts`, `strip_corpus.ts`,
    │                      # `imports_corpus.ts`, `tape_corpus.ts` and `tape_bench.ts` share, over the program the caller makes, and the
    │                      # `--profile corpus` binary's path
    ├── tsv_api.ts         # The packages' published API over one tsv engine: the shipped facade
    │                      # (`crates/tsv_wasm/npm/api.js` + `api_parse.js`) built over a binding's flat
    │                      # exports, and `TsvBinding`, the base the three wrappers (ffi/napi/wasm) share
    ├── tsv_artifacts.ts   # The measured tsv artifacts: per-build path/label/rebuild and crates (lists
    │                      # from crate_lists.ts), read by the freshness guard and the size table — and the path
    │                      # BUILDERS the three loaders (ffi/napi/wasm) resolve from, so what a guard
    │                      # checks is the file its loader opens
    ├── types.ts           # Shared types + `BaseImplementation` (the language-support pair)
    ├── versions.ts        # Version loading from package.json
    ├── wasm.ts            # WASM module loader (WasmImplementation — deno/nodejs target)
    ├── wire_inject.ts     # The wire:audit's MANUFACTURED inputs: whitespace injected into every
    │                      # Svelte tag/block head (or a lone CR / LS / PS anywhere), each variant
    │                      # graded against the canonical wire relative to its own base
    ├── yuku.ts            # yuku wrapper, BOTH cores from one class (parse-only)
    └── divergence/        # Divergence detection module
        ├── mod.ts         # Main exports
        ├── safety.ts      # Safety check (differential char-frequency vs prettier)
        ├── patterns.ts    # Known divergence pattern detectors (with traceability)
        ├── panic_errors.ts    # Crash classification: a native panic or WASM trap vs a rejection
        ├── expected_errors.ts # Expected-error fixtures (parse-rejection cases)
        ├── fixture_cases.ts   # Detector cases derived from the committed divergence fixtures
        │                      # (input = ours, the pinned prettier file = theirs; no sidecar)
        ├── fixture_io.ts      # The fixture reads, over a read-only handle on tests/fixtures
        └── validation.ts  # Audit: cross-ref patterns vs conformance_prettier*.md
```

## Error Tracking

Benchmark failures are recorded during the up-front pre-flight pass (each task runs
once per file untimed, `lib/preflight_sweep.ts`). A crash in one of tsv's rows
(`is_tsv_crash`) is no failure of this kind: it lands in no accept or skip set, and pre-flight
lists each with its row and file in the panic gate's FAIL block and exits 1 (§Parse-Conformance
Gates, the panic gate). Under Deno the native row is the `panic = "abort"` C FFI, so a panic
there ends the pre-flight process instead, which fails the run as well. A timed row's process
then sweeps the pre-filtered intersection
(or per-impl success set under `BENCH_MODE=union`), so throws during measurement
would be real bugs — they fail that process, and with it the run, rather than being
silently catalogued.

Two surfaces summarize what was skipped: the **effective corpus report** (per-benchmark
coverage rate, e.g. `⚠ biome 500/660 files (76%)`) and the **skipped files report**
(per-language FILES and file+error COMBINATIONS, plus per-benchmark counts, always
shown). Those two columns sit far apart — a file four impls reject in four different
words is one file and four combinations — so each is named rather than one standing in for the
other. A coverage-only
run (`BENCH_COVERAGE_ONLY=1`) retitles the first `COVERAGE` and prints every group,
skips or not: with no timed phase it is the run's whole terminal result, and the
spread across impls is the measurement there rather than a fairness caveat on it.
Per-file detail (paths, error messages, failure sets) is opt-in via `--verbose`, since
most universal-tsv failures are unsupported-syntax fixtures (SCSS in `.css`, JSX in
`.js`, early-stage proposals). When verbose, entries sort ascending by failure-set
size so rare / impl-specific failures land at the top, and the `Failed in:` line
collapses to `all tsv variants` when the failure set is exactly the tsv rows the run
registered in that language's groups (derived from the task tracking — which rows exist
varies by surface). All labels use display names (`tsv-internal`, `acorn-typescript`) rather than
internal trackingKeys. An impl failing on many files (e.g. WASM panics corrupting internal
state) shows in the coverage report and skip counts without `--verbose`.

## Known Issues

- **Corpus SAFETY robustness under `--all` load.** The safety check is differential
  vs prettier — it iterates the characters _ours_ deviates on and uses prettier only
  as a subtrahend — so the two sides can only fail in **opposite** directions, and
  each is guarded in-harness:
  1. **Native-side corruption would fabricate a violation** (only `ours`-side
     corruption can fake a loss). The native side is the N-API addon (`lib/napi.ts`),
     and every SAFETY finding is
     **self-verified at the verdict**: `corpus_compare_format.ts` re-runs the native
     format and requires byte-identity before recording it — corruption surfaces as a
     loud per-file `native format nondeterminism` error, never as a silent SAFETY
     count.
  2. **A prettier empty-output miss would mask a violation** (never fabricate one —
     an empty `prettier` inflates `prettier_excess`, which only cancels `ours`'s
     deltas). The in-process prettier (`lib/canonical.ts` — a separate host from the
     `tsv_debug` Rust sidecar) can intermittently return empty output under load. Guards:
     `corpus_compare_format.ts` errors on semantically-empty prettier output for non-empty
     source; the prettier cache neither stores nor returns semantically-empty entries; the Rust
     sidecar's `run_prettier` returns a hard `SidecarError::EmptyOutput` instead of `Ok("")`; and
     the bench itself (`lib/bench_sweep.ts` `empty_output_error` / `assert_output_present`, every
     format row) records an empty output for a non-empty input as a skip in pre-flight and throws
     in a timed sweep — otherwise an empty return during a timed sweep would silently drop that
     file's cost from prettier's sweep, the denominator of every published `Nx`. Deliberately
     **no retry** anywhere: a flaky oracle must stay loud.

  **Triage:** a SAFETY finding reproduces by construction (two in-run native runs
  agreed), so treat it as real; confirm root cause with the **native CLI** (`tsv
  format <file>` is deterministic) and diff semantic chars vs prettier. A `native
  format nondeterminism` or prettier-miss **error** is the environment acting up —
  re-run to clear it, and investigate if it persists. For "did my change regress?",
  diff the sorted `.safety[].path` lists before/after (a real regression is a _new
  path_, not a count bump); a change scoped to one printer/crate can't lose content
  in unrelated languages.
- **Parse benchmark overhead**: the transfer — the tape written, handed over and decoded —
  not parsing, dominates tsv's default parse rows (the report's
  **Transfer overhead** line, `parse_ns / internal_ns`). Use `tsv-internal` (Deno) or
  `tsv-wasm-internal` for raw parse speed. Every binding's default row takes the packages' tape
  route through the facade (`lib/tsv_api.ts`); the bindings differ only at the hand-over
  ([../../docs/tape_format.md](../../docs/tape_format.md) §Where it ships). Rust-side parse-vs-write timing: `cargo run --release -p tsv_debug --
  json_profile <paths>`; the decoder against `JSON.parse`, `npm run tape:bench`; the
  end-to-end split, `diagnostics/facade_probe.ts --transfer` (per binding: the parse alone,
  the C FFI's JSON export where it has one, the raw tape export, the row) and
  `wasm_json_probe.ts`; the same split across tools (tsv, yuku, oxc-parser's raw transfer: the
  call that builds nothing beside the row), `npm run transfer:split`.
- **A native addon that faults the host process kills the whole run**, not one file's score: no
  skip list can screen a fault whose trigger is heap-layout dependent, and a row cannot be scored
  past it. Every native parse row runs on the conformance corpus — yuku's included — so on a bump
  of a native third-party parser, re-probe that corpus in a child process before
  `npm run bench:conformance`; for yuku, test262's
  `language/identifiers/part-unicode-*-{,class-}escaped.js` family (long braced-escape
  identifiers) is the shape to probe first.
- **The oxc WASI binding's `errors` getter is CONSUME-ONCE.** On
  `@oxc-parser/binding-wasm32-wasi`, the first access to `result.errors` returns the
  real error array; every later access returns `[]` (the native `oxc-parser` package
  caches, so only the WASI path behaves this way). Any double-access check
  (`result.errors && result.errors.length`) therefore never fires — invalid input
  silently yields an empty `Program` (`end: 0` inside the `{node, fixes}` wrapper)
  and counts as parsed — a fabricated 100% `oxc-parser-wasm` conformance-coverage row while
  native oxc-parser correctly rejects.
  Rule: read getter-backed napi-WASI result fields **once into a local**
  (`lib/oxc_wasm.ts` does; `lib/oxc.ts` mirrors the form defensively). Two guards
  exist: the single-read pattern at the wrappers, and `bench_preflight.ts`'s
  `check_variant_parity` — after pre-flight, same-engine pairs
  (tsv↔tsv-wasm variants, oxc-parser↔oxc-parser-wasm, oxc-parser-raw↔oxc-parser, yuku↔yuku-wasm,
  rsvelte-parse↔rsvelte-parse-skip-expr-loc) are compared file-for-file and
  any accept-set divergence prints a `⚠ variant parity` warning (same engine ⇒ a
  divergence is a binding-boundary bug, not an engine difference).
  ⚠️ **The tsv pair is graded on a second, STRONGER axis, and that one is FATAL**: an
  accept set only records whether a file threw, so it is blind to two bindings of one
  engine returning different CONTENT. For the rows `sibling_outputs_must_match` names
  (tsv's own, plus `oxc-parser-raw` ↔ `oxc-parser` — one parse over two transfers, whose
  shared payload tier rests on equal bytes; the other third-party pairs keep the warning,
  and rsvelte's option pair is excluded because its variant drops payload by design), pre-flight digests each
  output and a byte divergence over the files both accepted exits non-zero. Under Node
  and Bun the native row IS the N-API addon on the `napi` profile, which makes this
  the standing correctness check on the artifact the native npm packages ship.
- **The oxc WASI binding has its own pin, moved with `oxc-parser`'s after a probe.**
  It is force-fetched at its `force_installed` pin (§Cross-Runtime). Node and Deno load
  its default entry; Bun can take only `parser.wasi-browser.js`, which depends on the
  live-resolved `@napi-rs/wasm-runtime` agreeing with the alpha `@emnapi/core` the binding
  installs NESTED — when they disagree it fails (`this.bridge.setLastError is not a
  function`) and oxc-parser-wasm is absent from Bun's report (`package.json` `//oxc-wasi`).
  Same shape as the other per-runtime load splits in §Cross-Runtime, and equally silent in the
  TABLES: an unloadable impl is absent, not fatal, so the row simply
  leaves both surfaces — only `unavailable` records the cause. Probe the CANDIDATE
  binding on every runtime before raising that pin (../../docs/benchmarks.md §Updating
  dependencies carries the commands — a bare import resolves the INSTALLED binding and
  so always passes), and hold it back if Node or Deno fails; hoisting the alpha to the
  tree root works and was deliberately declined. If the two pins differ, the `oxc-parser`↔`oxc-parser-wasm` parity pair spans
  two oxc versions, so its accept-set warning can be an engine change rather than a
  binding bug.
- **TypeScript canonical parser**: acorn-typescript fails on some modern syntax
  (files skipped) — and the reverse, files tsv fails that acorn accepts, is a known
  parse gap.
- **prettier-plugin-svelte verbatim fallback**: when the embedded formatter throws on
  any construct in a `<script>` block (e.g. `@(a?.b)()` decorators crash prettier's
  typescript parser), the plugin emits the whole block verbatim — a corpus diff on
  such a file is prettier's error fallback, not a real style divergence. See
  ../../docs/conformance_prettier.md §Tooling for the triage procedure. The fallback
  is also a silent NO-OP — the call returns normally — and oxfmt's bundled copy of
  the plugin has it too, so in the bench it would hand either row a free file;
  `PRETTIER_DEBUG` turns it into a throw, and both wrappers set it at init
  (`lib/reject_probe.ts` `surface_embedded_format_errors`), with a rejection probe
  that fails the impl if it ever stops taking.
- **oxfmt × Deno timer interaction (workaround in place)**: once `oxfmt.format` runs
  once, Deno's timer wheel processes exactly one further `setTimeout` callback and
  then stalls all subsequent timers indefinitely. Repro: `await
  import('oxfmt').then((m) => m.format('file.ts', 'x=1', {useTabs:true}))` followed
  by two `new Promise((r) => setTimeout(r, 50))` — the first resolves, the second
  never does. Independent of oxfmt version (reproduced with 0.28.0, 0.50.0, 0.53.0,
  0.57.0 on Deno 2.8.3), so the regression is on the Deno / napi-rs side; re-test the
  repro before ever removing the workaround. ⚠ It does NOT reproduce on Deno 2.9.7 —
  every timer in the repro fires, at the oxfmt pin on either side of a bump — so the
  runtime no longer forces the workaround. The hazard is to any timer awaited AFTER an
  oxfmt call in the same process, and the timed phase no longer has one to hit: a row is
  timed in a process of its own (`bench_row.ts`), one task, so the timing library's
  inter-task cooldown never runs — the process still sets `cooldown_ms: 0`, and writes
  its result and exits without awaiting a timer. Async measurement loops (`prettier`,
  `oxfmt` itself) are unaffected because their per-iteration awaits resolve via
  microtasks, not timers. The pre-flight process calls oxfmt among every other impl, and
  awaits no timer after it either. Keep it that way: a `setTimeout`-based wait added to
  either process would hang under an affected Deno.
- **wasm-opt** runs with explicit feature flags in `crates/tsv_wasm/Cargo.toml` —
  Rust 2024's bulk-memory and nontrapping-float-to-int ops, plus the simd128 and
  multivalue features the `.cargo/config.toml` rustflags enable, are passed by name
  to wasm-opt v117 (it rejects instructions whose features aren't named), giving
  ~−2% gzipped on the WASM bundle.

## Diagnostic scripts

These live under `diagnostics/`. Most are ad-hoc, not wired into a task. Each
module's own doc comment is the full reference (rationale, findings, exact run
command); the table is the index. They run under Node, each from its root in `roots/`
(`node benches/js/roots/<script>.ts`, the library under `diagnostics/`), the harvests among
them (§Harvests), but for `facade_probe.ts` and `biome_heap_probe.ts`, which run as they are
under each runtime they name. All run from the repo root
(corpus/artifact paths are CWD-relative). Each library takes its engines, readers, and
stdout as deps, so its unit suite drives it over fakes (`diagnostics/*_test.ts`, in `test:node`;
`biome_oxfmt_diff.ts` takes biome and oxfmt from its root too); `wasm_json_probe.ts` has none (it
only times).

**Any diagnostic that loads the whole implementation set needs BOTH tsv artifacts built,
and fresh** — the native binding *and* the `pkg/all/nodejs` WASM bundle — because those two
plus `canonical` are REQUIRED and a load failure in any of them throws (§Report files), and
because `init_implementations` runs the executed-artifact freshness guard itself (§Artifact
Freshness Guard), so a stale one aborts with the rebuild hint (`BENCH_STALE_OK=1` downgrades
it). The set's init runs one program: `rsvelte-fmt`'s platform binary from the bench install
(`lib/rsvelte.ts`, `node:child_process` with the inherited environment plus the
`PRETTIER_DEBUG=1` the harness sets), for its `--version` and its config, embed, and reject
probes, though no diagnostic that loads the set reads its row. The two
over-acceptance tools load the addon at the `corpus` profile
(`npm run build:napi:corpus && npm run build:wasm:all:nodejs` first), so a panic is caught, and
a crash in either tsv row is graded neither way but fails the run, listed with its engine and file; `wasm_json_probe` loads the bench's profile-guided addon
(`npm run build:bench:pgo`), since the split it prints is the bench rows'. The two with tasks
— `css:over-acceptance` and `ts-repo:over-acceptance` — build what they need themselves.
`skip_triage` reads tsv's native verdict and the oracle's alone, so it loads the comparison
tools' engines instead (`npm run build:napi:corpus` first), no WASM bundle and no program.

Documented above, though they live here: the parse-conformance gates
(`svelte_fixtures_compare.ts`, `ts_fixtures_compare.ts`, `ts_repo_compare.ts` →
[§Parse-Conformance Gates](#parse-conformance-gates)) and the harvests
(`wpt_css_harvest.ts`, `svelte_reject_harvest.ts`, `prettier_jsx_harvest.ts`,
`svelte_styles_harvest.ts` → [§Harvests](#harvests)).

| Script | What it does | Task |
| --- | --- | --- |
| `corpus_stats.ts` | corpus/candidate-dir size + language + degenerate-case stats (reuses `lib/corpus.ts` filters via `stream_entry_candidate` — no fixture heuristic; fixture-like segments are WATCH flags for a manifest `exclude`) | `corpus:stats` |
| `skip_triage.ts` | parse-**parity** gate: buckets every corpus file by *asymmetry* (`parity` / `sanctioned_over_rejection` / `over_acceptance` / `unexpected_over_rejection`), exiting 1 on the last. A tsv crash (`is_tsv_crash`) is never a verdict: it goes to the `panic` bucket whatever the oracle said, each is listed with its file (the JSON has all, stderr the first ten), and any fails the run once the report is out (on the `corpus` addon a panic is a thrown `panic: <payload>`; a `panic = "abort"` build would abort the process with no report). Takes an optional corpus dir (defaults to the `gates` view — the `../corpora` snapshot + prettier suites); point it at Svelte's adversarial `tests/` for the residual gap list | — |
| `test262_compare.ts` | test262 differential, tsv vs oxc-parser, from `tsv_debug test262 --emit-manifest`. Surfaces positive tsv real-bug candidates + negative early-error gaps; numbers move with the pinned oxc version. No biome — its js-api has no parser to grade. See `docs/conformance_test262.md` §Differential | — |
| `css_over_acceptance.ts` | the `parse/css` sibling of the row below — per-tool accepts over the files `svelte/compiler`'s `parseCss` rejects, computed live from the conformance corpus (no harvest cache: nothing else consumes the list). Its reason to exist is sharper than the TS one's, because CSS is the surface that CANNOT filter to valid inputs — `parseCss` accepts malformed CSS and rejects valid modern CSS it doesn't implement, so filtering would drop files tsv also fails. The reject count is PINNED (`CSS_REJECTS_PIN`), which is what makes the reference row's grammar moving visible instead of silently reshaping the published coverage. The `svelte/compiler` row must read 0 (it built the list). `--pin-only` grades the pin alone, oracle only and stamped — the `bench:pins:suites` leg | `css:over-acceptance`, `css:over-acceptance:pin` |
| `ts_repo_over_acceptance.ts` | per-tool OVER-ACCEPTANCE over the tsc corpus — the files tsc's own PARSER rejects (`.cache/ts_repo_rejects.json`). The axis coverage structurally cannot show: coverage counts accepts, so it can only reward permissiveness, and every conformance corpus is therefore filtered to VALID inputs. Read inverted (lower is better) and as a PROFILE, not a gate — a deferred early error is a documented tsv posture, and the per-file gate on tsv alone is `conformance:ts-repo`. The `tsc` row must read 0 (it built the list); anything else fails the run as a stale cache | `ts-repo:over-acceptance` |
| `biome_oxfmt_diff.ts` | 4-way formatter differential (tsv vs prettier vs biome-wasm vs oxfmt) so a tsv-vs-prettier divergence can be bucketed *tsv alone* (candidate bug) vs *tsv + another agree* (candidate sanctioned divergence). Prettier is routed through the **typescript** parser, never babel | — |
| `wasm_json_probe.ts` | splits the default parse rows' cost into pure parse vs materialization (the tape route) for native + WASM, beside `JSON.parse` of the same wire for reference | — |
| `wasm_format_probe.ts` | WASM **format** wall-time A/B at single-digit-% resolution (paired discipline: interleaved pairs, in-run A/A noise floor, byte-identity gate) | — |
| `wasm_memory_probe.ts` | WASM **linear-memory high-water** for `format()` — the axis the wall-time probe can't see, and the gate for doc-IR memory work. `--cold` (per-file cold-start peak) or default steady-state | — |
| `facade_probe.ts` | what the packages' facade costs per call over the flat exports beneath it, per binding × operation × language, and what separates a `tsv-wasm` row from the staged `@fuzdev/tsv-wasm` entry (which needs `npm run build:npm:all`). Same paired discipline (rotated interleaved arms, in-run A/A floor, byte-identity gate, `facade_identity.ts`, which a tsv crash in any arm fails) over three sets — the perf corpus, its smallest tenth, one minimal source — plus the facade's one O(source) step (`isWellFormed`) priced alone; `--transfer` adds the tape route's split — the parse alone, the C FFI's raw JSON export (under Deno alone: the npm engines emit no JSON wire), the raw tape export — as diagnostic arms (`wire` / `transcode` / `decode` readings, the first two only where the JSON arm exists; `transcode`'s ns is the tape copy's write plus the words' hand-over less the JSON string's crossing). Runs under **all three runtimes** (its own load path, not `init_implementations`) | — |
| `biome_heap_probe.ts` | does biome's sweep time move with its leaked wasm linear memory, per runtime? N consecutive full sweeps of one format row under a reset regime (`never` / `every` / the production rule), wall beside heap size, grow count and JSC's own heap stats per sweep; `--prelude prettier,oxfmt,…` first runs the group's earlier rows in the same process — a SHARED process, which the bench is not (§Process model), and the state that decided the answer on bun. Runs under **node and bun** (not `deno task`: `node --expose-gc --disable-warning=ExperimentalWarning …` / `bun --expose-gc …`); what sized `RESET_GROWTH_BYTES` | — |
