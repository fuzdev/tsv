# Benchmarking & Corpus Comparison Infrastructure

> The JS harness: benchmarks, corpus comparison vs Prettier, and the
> external-oracle conformance gates.

**Directory note:** the **runtime-neutral** JS harness — named `js`, not `deno`, because the
same code runs under Deno, Node, and Bun ([Cross-Runtime](#cross-runtime-deno--node--bun)). The
tools that are not the bench (the comparison tools, the harvests, `diagnostics/`) are Node
entries under `roots/` (`facade_probe.ts` and `biome_heap_probe.ts` aside, which run under each
runtime they name, and `strip_fixtures.ts`, its own Node entry); `smoke` is portable. It is no
published package, and no published package imports it.

A root binds the library module of the same name, here or in `diagnostics/`. The comparison, harvest
and diagnostic libraries take their engines, readers and stdout as deps, so their unit suites drive
them over fakes (in `test:node`); nothing here harvests in a test. A module's header is its full
reference, and a task's section in [../../docs/tasks.md](../../docs/tasks.md) says what it chains and
reaches. Beyond those:

- **What a published number means, how a compared tool's row is built, binary sizes, bumping a
  dependency or an oracle**: read [../../docs/benchmarks.md](../../docs/benchmarks.md)
- **A pinned count moved**: read [../../docs/gate_counts.md](../../docs/gate_counts.md)
- **What an audit proves and where it gates**: read [../../docs/audits.md](../../docs/audits.md)
- **A divergence pattern, or a SAFETY report**: read
  [../../docs/divergence_detector.md](../../docs/divergence_detector.md)
- **Fixing formatting differences the corpus shows**: read
  [../../docs/workflow_corpus.md](../../docs/workflow_corpus.md)
- **`conformance:ts-repo`, its buckets and ledgers**: read
  [../../docs/conformance_tsc.md](../../docs/conformance_tsc.md)
- **A `BENCH_*` variable or a bench flag**: read `bench.ts`'s header; `lib/bench_config.ts` reads
  the variables

## Gate map

> Which check runs which corpus/oracle, and when. `npm run check` needs only this repo (no Deno) — its
> two sibling-checkout legs (`roundtrip:audit:prettier`, `discovery:audit`) widen onto
> `../prettier` / `../corpora` when present and loud-skip when not, so a bare clone passes. Every
> other corpus gate *requires* sibling checkouts (`../corpora`, `../svelte`, `../acorn-typescript`,
> `../typescript`, `../prettier`, `../prettier-plugin-svelte`, `../test262`, `../wpt`), so they run at
> dev/release cadence and CI runs none of them.

- **Every commit**: `npm run check`. Its legs, in order, are the `check` script in the root
  `package.json`; what each audit among them proves is ../../docs/audits.md §Overview.
- **Release, publish Step 3b**: `npm run conformance:all`, over the `gates` view and the upstream
  suites ([below](#pre-release-aggregate--conformance--conformanceall)).
- **Release, publish Step 3c, and after a printer change**: `npm run audit:corpus`, over the
  `robustness` view and the prettier suites. `npm run idempotency:sweep` runs its F1 leg alone.
  After a Svelte printer change, also run `npm run render:audit -- <paths>`: it needs the sidecar, so
  it is no leg of `audit:corpus`.
- **The staged packages, publish Step 6 and CI's `artifacts` job**: ../../docs/audits.md and
  ../../docs/tasks.md §`release`.
- **On demand**: the bench, `wire:audit`, `divergence:audit`, the over-acceptance profiles.

A new audit joins this list only if it runs at a cadence the list doesn't name; its row and section
go in ../../docs/audits.md.

**JS parser (test262) IS release-gated** — `conformance:test262` (`tsv_debug
test262 --gate`) gates the exact test262 **positive-parse** count
(`POSITIVE_PASSED_PIN` in the command); the negatives are the deferred
early-error frontier (reported, not gated). **Only CSS-WPT grading (`../wpt`) stays
manual** — its frontier is deferred §5.5 error-recovery, and real-CSS regressions
are already partly caught by `corpus:compare:parse` (CSS AST vs `parseCss`).

**Preflight.** `npm run doctor` checks the whole chain (runtimes, canonical pins,
checkout alignment, oracle presence, corpus entries, build artifacts) ahead of time.

**`npm run check` cannot prove real-code robustness.** `tests/fixtures` is
format-stable by construction, so it never exercises a content-loss / panic / reflow
bug on real source. The extension-robustness bar is therefore two release-cadence
gates over real code: **Step 3b**'s `corpus:compare:format --all` SAFETY (content
loss vs prettier) and **Step 3c**'s `audit:corpus` (the pure-Rust half).
`roundtrip:audit:prettier` narrows that gap without closing it: the prettier suites are hand-written
edge cases — no app code, no real Svelte components, and only the reparse question.

**The JS suites and typechecks that need the bench install are not in `check`**, since CI installs
none: after a harness or `scripts/` change run `npm run typecheck:js`, and after a change to the
canonical wrappers or the engine loading, `npm run test:node:canonical`.

## Cross-Runtime (Deno + Node + Bun)

The bench runs under all three from one shared codebase, because a single-runtime bench can
silently fold a runtime-specific effect into an engine number. A per-runtime
delta on the same row is the detector. Each runtime writes its own report; `bench:compose` folds
them and flags siblings that don't compare (another commit, machine or build, unequal file sets, a
missing row) — `compose_reports.ts` documents each flag.

- **Portable shared modules.** Shared/entry modules use `node:` builtins (Deno
  supports them, so files and subprocesses go through them) + `@fuzdev/fuz_schema` +
  `@fuzdev/fuz_util`'s pure modules (`args`, `benchmark*`, `stats`, `time`) — **no `Deno.*`, no
  `@std/*`**. The only genuinely runtime-specific files are the native loader (`ffi.ts` `Deno.dlopen`
  vs `napi.ts` `process.dlopen`) and the WASM target the loader picks. The corpus loader and the
  prettier-output cache stay on `node:*` too, since Bun's bench loads both modules; the roots bind
  gro's host modules.
- **Run the tools from the checkout's root**, where the corpus loader's paths resolve. Several
  refuse any other directory.
- **The native row differs by runtime, fairly**: FFI (`tsv_ffi`) under Deno, N-API (`tsv_napi`) under
  Node and Bun — the same engine behind another binding. Both are profile-guided
  (`npm run build:bench:pgo`, `lib/pgo_bench.ts`).
- **The WASM row uses each runtime's own wasm-pack target bundle**, built with `tsv_wasm`'s `bench`
  feature. The shipped web bundle is deliberately not used (no published build
  compiles `parse_internal_*`).
- **tsv's rows call the packages' published API over each binding** (`lib/tsv_api.ts`), argument
  checks included, as every third-party row pays its own package's front door.

**Dependencies: `package.json` is the source of truth.** Its `//` keys hold the reasons and traps of
the packages that have any: read a package's before bumping it. Every runtime consumes the one
`node_modules`: Deno via `"nodeModulesDir": "manual"` in `deno.json`, Node and Bun directly.
No jsr or remote deps: everything imports npm packages by bare specifier or uses `node:` builtins
(`deno.json`'s `lock: false` rests on it).

**Install with `npm run bench:install`** (`install_deps.ts`), always — a plain `npm install`
**prunes the `@oxc-parser/binding-wasm32-wasi` binding**, which the installer force-fetches back
(why: ../../docs/benchmarks.md §Updating dependencies). Re-run after a dep bump or a stray
`npm install`. A missing or stale install stops a run before it measures or grades anything
(`lib/check_node_modules.ts`).

## Corpus

One tagged entry list (`lib/corpus.ts` `corpus_entries()`, paths relative to the project root). A tier
names which views an entry reaches, never who wrote it: authorship is each collection's manifest
`origin` (`own` | `third_party`). Real code is the pinned `../corpora` snapshot. `COLLECTIONS`
(`lib/corpus_collections.ts`) places
each of its collections by name and says only whether the bench measures it — placed means gated
either way, an `own` collection is never benched, and a bench-only slice is narrowed in the
snapshot's manifest. Placing a collection adds rows to the corpus pins files and moves no other
collection's; for a benched collection with Svelte `<style>` blocks, the pins files'
`svelte_styles` row and `SVELTE_STYLES_BLOCKS_PIN` move too. A collection the snapshot
vendors and `COLLECTIONS` doesn't place is in no view; each corpus gate lists such collections on one
line, as `doctor` does.

Every tier a bench or gate view holds is version-pinned, so
**every count pin gates over the whole view**. **SAFETY (content loss)
gates over every file.** Each consumer selects a **view**:

- **`perf`** — `benched`, all real code, and all of it third-party: upstream framework source,
  Svelte libraries and tools, CSS frameworks and neutral TypeScript. The author's own collections are
  `gated`, not `benched`: they are held out as the training input for profile-guided native builds, so
  no published number is measured over a binary's own training input
  ([docs/benchmarks.md §Fairness caveats](../../docs/benchmarks.md#fairness-caveats), the PGO policy's
  disjoint training corpus). The CSS set additionally carries the `svelte_styles` per-collection
  concats harvested from the perf view's `<style>` blocks. The snapshot's manifest leaves each
  upstream's test-fixture subtrees behind, and the loader drops only the directory names every walk
  skips (`should_exclude` in `lib/corpus.ts`, `cursor/` among them); `*.test.ts` and `.d.ts` files
  stay — both are real code. This is what `npm run bench` measures. **This framing is the source of
  truth for the public benchmark page's "What's measured" prose — keep them in sync.**

  **Every in-scope tool must process every file**, because it's code that ships: after the perf
  pre-flight, `bench_preflight.ts` HARD-FAILS on any per-file failure of a timed row not excused by
  `lib/perf_omit.ts` (`PERF_OMITS` — kept minimal, each entry typed by why the tool fails, and never a
  failure of tsv's own). The list is a **RATCHET**: a full run also fails on an entry
  that excused nothing, and any run on a failure two entries both claim. An entry written
  too broadly is caught by nothing, so keep each `path` narrow enough to name one file.
- **`gates`** — `benched` + `gated` + `prettier_fixture`: the perf view, the `gated` collections, and
  Prettier's `tests/format/{typescript,js,css,html}` suites and prettier-plugin-svelte's `test/`
  (`.html` treated as Svelte, files with a companion `options.json` skipped) — deliberately tricky
  edge cases. The correctness gates keep this
  scope, raw suites included, since their sanction lists and documented-divergence coverage were
  reviewed against it.
- **`conformance`** — the hard parse cases only: the `prettier_fixture` suites (less what
  Prettier's own harness marks invalid, `lib/prettier_fixtures.ts`) + the parse-conformance `suite`
  entries — Svelte's compiler tests, the wpt-css harvest cache, the test262 graded-positive
  path list, and the **tsc-corpus** valid list (`harvest_ts_repo.ts`, the TypeScript-specific set).
  Deliberately **excludes every snapshot tier**, so the conformance
  coverage surface and the perf corpus are mutually exclusive: perf is the "every in-scope tool
  must fully process it" corpus, conformance is where sub-100% coverage is the metric. This is what
  `npm run bench:conformance` measures.

  It is filtered to valid input where something can say what is valid, because coverage counts accepts
  and so rewards permissiveness. The Svelte files `svelte/compiler` rejects leave it. **Svelte only** —
  svelte/compiler is the parser tsv is a strict drop-in *for*; `acorn-typescript` **trails**
  modern TS/JS (its rejects include valid code tsv correctly parses) and `parseCss` is lenient, so
  neither is a validity oracle and TS/CSS get no reject cache. JSX in a `.js` fixture leaves it too,
  as out of scope for every parser here rather than invalid.
- **`robustness`** — the WHOLE snapshot + the `svelte_styles` cache + the **live diff** (the files of
  the author's working trees the snapshot doesn't hold byte for byte), for the
  real-code robustness sweeps (`audit:corpus`, `idempotency:sweep`). Nothing here is counted or
  pinned.

The `CorpusLoader` view is required at every construction site — the view decides what a number
or gate verdict means, so there's no implicit default to inherit by accident.

**Missing entries fail fast** — the loader checks every entry up front and throws listing the
missing paths, so a partial checkout can't silently shrink a perf number or let a correctness gate
pass while grading less than it claims. The derived harvest caches and the `live` working trees are
`optional`, and `BENCH_ALLOW_MISSING=1` opts the bench into a partial corpus explicitly.
Which absence is fatal is `MissingEntryPolicy`; a grade that pins one language's count takes it through
`load_pinned_language_corpus` ([§Harvests](#harvests)).

## Corpus Comparison

Compare formatting output against Prettier on arbitrary codebases.

```bash
npm run corpus:compare:format -- --all                # the gates corpus view: ../corpora + prettier suites (§Corpus)
npm run corpus:compare:format -- ../some-project      # one project, recursive, its test fixtures included
npm run corpus:compare:format:run -- ../some-project  # skip the addon rebuild (freshness-guarded)
```

⚠ For an upstream the snapshot vendors, pass its collection (`../corpora/collections/svelte`), not the
checkout, whose test fixtures would be scanned too. The flags are in ../../docs/workflow_corpus.md
§Corpus Compare Options.

What the run reports per file is `known` (every diff hunk claimed by a pattern), `partial` (some
unclaimed), `unknown`, or `SAFETY` (content lost or added beyond what prettier's own output loses or
adds), which fails any run. A full `--all` also fails when a per-source count leaves its pin.

**The comparison tools load tsv's N-API addon at the `corpus` profile, by a parameter**
(`COMPARE_PROFILE`, through `lib/compare_engines.ts`). It matters:
`corpus` is `panic = "unwind"`, so a panic is a reported per-file `panic: <payload>` error the
panic gate fails on, where a `panic = "abort"` build kills the run. The **bench** and **smoke**
tasks deliberately name no profile: unset, the loaders open the profile-guided builds
`build:bench:pgo` stages — the artifacts they measure — and both refuse a set `TSV_FFI_PROFILE`,
which would load a plain build in their place.

**Prettier-output cache.** The oracle's outputs come from a content-addressed cache
(`lib/prettier_cache.ts`), which holds successes only. **Scope**: this tool + the conformance driver
only — never the bench (it times prettier), never the fixture validator (live by design).
`TSV_PRETTIER_CACHE=0` disables; `npm run bench:clean` wipes.

## Parse Comparison

Deep-diff tsv's parse output against the canonical parsers (acorn-typescript / `svelte.parse` /
`parseCss`; for a JS path plain acorn, then acorn-typescript where acorn refuses the file) — the
parser-side sibling of the formatting comparison. This
is the external oracle the internal identity gates can't provide: fixtures cover curated cases and
the wire-JSON writer is the sole emission path, so a writer bug (e.g. an untranslated position
field) on an uncurated shape is invisible without a canonical-parser comparison at corpus scale.

```bash
npm run corpus:compare:parse -- --all                     # full corpus; also --filter, --limit, --multibyte-only, --json
npm run corpus:compare:parse -- tests/fixtures --fixtures # each fixture's parse-pinned documents (a `conformance` leg)
npm run wire:audit                                        # the same comparison over injected inputs (../../docs/audits.md)
```

Method: ASTs are **raw-diffed with no pre-diff normalization**; diffs are classified
against the documented divergences (`docs/conformance_svelte.md`) at the reporting
layer only, so a bug in our own divergence reasoning surfaces as an undocumented
group instead of being silently absorbed. The one pre-diff step is no divergence: the
oracle's module dialect is read as tsv's one import/export shape (`lib/oracle_dialect.ts`,
`docs/conformance_svelte.md` §Module dialect).
Parse failures on either side are counted and skipped — `skip_triage.ts` is the
dedicated tool for those.

**Two arms, one run.** Every file is graded twice, and the two arms never blend their
tables: the span-only wire the addon ships, and the `loc`-bearing wire no binding ships, asked of
one `tsv_debug` process. An undocumented group in either arm fails the run, and so does a file the
two wires give different verdicts on.

- **When triage confirms a new group is intentional**, add a matcher to `lib/parse_divergences.ts`
  AND catalog it in `docs/conformance_svelte.md` (or `docs/conformance_svelte_ts.md` for a
  TypeScript-parser divergence). Gate the matcher on the shape its catalog entry describes.
- **A `loc` difference is never a matcher's question.** It is a bug until a named tolerance row
  claims it (`lib/loc_tolerance.ts`, Svelte only — TypeScript `loc` is exact against acorn). A tsv
  `loc` on an object the oracle gives none is accepted, for Svelte and CSS, only for the object kinds
  `LOC_SUPERSET_KEYS` pins there.
- **`wire:audit:terminators` is ⚠️ RED BY DESIGN**, a discovery tool like `compile:fuzz`. It samples,
  and a fixture edit redraws the sample, so never pin its findings; `wire:audit` is a census and
  green.

⚠️ **`fixture_declared_divergence` reaches the whole document.** A `_svelte_divergence` input whose
two parses still equal its committed `expected_ours.json` / `expected_svelte.json` (the pair
`fixtures:validate` grades) has EVERY span difference classified `fixture_declared_divergence` —
equivalent to excluding those fixtures from span grading while still grading their `loc` and
`name_loc`. The moment either parse drifts from its pin, every difference grades; until then a
divergence baked into `expected_ours.json` stays invisible here, as it does to `fixtures:validate`.

## Parse-Conformance Gates

Three gates run tsv's parsers against an upstream suite, and each enforces **verdict parity**. The
two fixtures gates add an **AST-shape** deep-diff (report-only), through the engine
`corpus_compare_parse.ts` grades with. All accept `-v`, `--json`, and a subtree path.

**Verdict parity buckets over-rejections** (tsv rejects what the oracle accepts)
into `SANCTIONED` (tsv diverges *deliberately*; shared list `lib/parse_sanctions.ts`),
`KNOWN_GAPS` (tsv wrong; a tracked drop-in gap that must only shrink, an in-file allowlist per
gate), and `unexpected` (a NEW gap — **exits 1**). `over_acceptance` (tsv accepts, the oracle
rejects) is a deferred early-error: its findings are reported, not gated, but a full run pins their
count exactly, with the scanned and agreeing counts (`lib/gate_counts.ts`). Green at baseline = every
gap is sanctioned or tracked.

A full-suite run also **freshness-checks the ledgers**: an entry that matched no over-rejection fails
the run (delete it when its gap is fixed; update the pattern on an upstream rename). In the two
fixtures gates a checkout whose version differs from the pinned oracle's only warns;
`pins:audit:checkouts` is where it fails.

**The two fixtures gates' oracles are LIVE parsers, never committed artifacts**
(`conformance:ts-repo` alone grades against tsc's committed baselines). A committed artifact can
drift from the pinned version that defines fixture correctness, and the live parser
is exactly what `corpus:compare:parse` diffs against, so the two stay consistent by
construction.

### `conformance:svelte-fixtures`

tsv's Svelte parser vs **Svelte's own compiler test suite**
(`../svelte/packages/svelte/tests`) — the drop-in-parser analog of test262 (JS) and
the WPT harness (CSS), graded by the live modern parser; why none of the suite's own files is the
oracle, and which inputs are in scope, is `diagnostics/svelte_fixtures_compare.ts`'s header. A merely
*lenient parser* is not grounds for a sanction — tsv is
a drop-in for Svelte's parser — so the SANCTIONED list is currently **empty** here.
The adversarial fixture tree exposes many AST-shape edge divergences; triaging each
into the shared `DOCUMENTED_MATCHERS` or fixing it as a writer bug is a tracked campaign, so
that half does **not** gate yet.

### `conformance:ts-fixtures`

tsv's TypeScript parser vs **acorn-typescript's own test suite**
(`../acorn-typescript/test`, adversarial `input.ts` fixtures): the TS edge cases real-world code can't
reach. Sanctions here are deprecated syntax tsv declines (`TS_FIXTURE_SANCTIONS`). This corpus is
near-clean, so its AST-shape half can
become a gate once its undocumented groups reach zero.

### `conformance:ts-repo`

tsv's TS parser over `../typescript/tests/cases` — the WHOLE corpus, every
single-file `.ts` plus every TypeScript unit of the `@filename` multi-file tests —
using **tsc's OWN baselines as the validity oracle**: a
`tests/baselines/reference/<name>.errors.txt` with a `TS1xxx` code = tsc's grammar
rejects, no `TS1xxx` = tsc accepts. Only an **untracked** over-rejection fails the gate,
whether acorn shares it or not; every ledger is freshness-checked on a full-corpus
run, so a fixed gap must leave its ledger. The full model is
[docs/conformance_tsc.md](../../docs/conformance_tsc.md).

### Pre-release aggregate — `conformance` / `conformance:all`

`npm run conformance` chains its preflights and harvests, then the strip, import-record and tape
differentials (`strip:corpus`, `imports:corpus`, `tape:corpus`), then runs the three gates above,
`corpus:compare:parse`, `corpus:compare:format` and `render:audit` through one driver
(`conformance.ts`), which stops at the first failing leg and takes no arguments: use the per-leg
tasks to scope or triage. `npm run conformance:all` puts the quick pure-Rust test262 gate first, and is
what publish **Step 3b** runs. The typechecker's `tsc_conformance` tasks
are deliberately NOT legs — `tsv_check` is experimental and may never ship, so its
gates stay on-demand (../../docs/typechecker.md).

**A run that graded nothing FAILS**: a missing checkout, an empty scope, or a run whose every file
errored or was skipped, so a manual `npm run conformance` can't green-skip a leg. The one tolerance
is publish's own preflight, which warn-skips a dry run and fails a `--wetrun`. In
`corpus:compare:format` SAFETY gates and an intentional style divergence only warns.

**A caught panic hard-fails both corpus tools, on every run** (not just `--all`, and never inside
a bucket): every shipped artifact but the N-API addon dies on that same input, so it must not land in
the run's mildest bucket. Any tool that grades tsv classifies what its own tsv call threw with
`is_tsv_crash` (`lib/divergence/panic_errors.ts`) — by the thrown value's type, never by its message
alone, since a rejection quotes the source — and does it BEFORE `check_expected_error`, whose
patterns key on file *content* and would file a panic as an expected error.

## Divergence Detection

The formatting comparison's known-divergence patterns live in `lib/divergence/patterns.ts`. Adding one,
the safety check, and what the coverage numbers mean:
[../../docs/divergence_detector.md](../../docs/divergence_detector.md).

- A pattern must explain specific diff hunks, not just match global file properties.
- Its `fixtures` list is an assertion `test:node` grades in `check`, against each fixture's committed
  prettier forms. A listed fixture that goes partial fails unless `KNOWN_PARTIAL`
  (`lib/divergence/fixture_coverage_test.ts`) names it, and a stale entry fails too, so that list can
  only shrink.
- `npm run divergence:audit` computes coverage over every documented fixture. Its report is the
  work-list, and it exits 1 while any fixture is undetected, as some are by design. Read the counts
  live rather than from any doc.

## Benchmark Commands

The everyday tasks are in the root [CLAUDE.md](../../CLAUDE.md) §Benchmarks; what each task chains
and why, ../../docs/tasks.md §`bench` onward.

- **Every bench task that measures builds the whole artifact set first**, `bench:conformance`
  included (`bench:compile` builds the profile-guided pair alone). If an edit reached the binaries,
  the build runs the profile-guided pipeline, which takes minutes and needs `../corpora` at its pin
  and `llvm-tools-preview`. The `:run` tasks skip the build
  ([§Artifact Freshness Guard](#artifact-freshness-guard)).
- **Full runs overwrite the committed report**; a limited or filtered one doesn't without
  `--save-report`.
- **Without bun (or Deno, for its row)**, run the per-runtime tasks you DO have —
  each writes its own sibling and `bench:compose` folds whatever exists. `npm run bench` itself needs
  a real Node and Bun, and checks first: a `node` found under `deno task` can be Deno's own shim.
- **`deno task smoke`** (also `smoke:node`, `smoke:bun`) catches an implementation that is broken
  outright before a full bench. It is no correctness gate.
- **`npm run bench:clean`** wipes `baseline.json`, the timestamped results pairs, any kept run
  directory and all of `.cache` (the harvest caches and the prettier cache), preserving the committed
  `report.*` files.

**Conformance measurement** is per-tool PARSE COVERAGE over the fixtures-only `conformance` view →
`report.conformance.node.{json,md}`. Specific to this surface:

- **`tsc`, `oxc-parser+semantic` and `yuku+semantic` are rows here and only here**. JS files
  are read as JS here (`SourceFile.js`), as the untimed corpus comparisons read them
  (`dialect_of_path`): the perf corpus stays TypeScript throughout, so a timed row does one kind
  of work.
- **Read the per-source tables, not a group's aggregate**, which
  blends corpora answering different questions: on the tsc corpus `tsc` is the ORACLE (100% by
  construction — the harvest keeps exactly what it accepts), as `svelte/compiler` is on the Svelte
  set, while on test262 and the prettier suites it is an independent parser.
- **Coverage-only + node-only by design** (`BENCH_COVERAGE_ONLY=1`): coverage is a pre-flight
  product and runtime-invariant, so one node run is the whole surface.

The timed parse-throughput over this adversarial corpus has no consumer, so no task produces it;
to investigate, run `BENCH_CORPUS=conformance node --expose-gc benches/js/bench.ts` (coverage flag unset) — it
overwrites `report.conformance.node.*`, so re-run `bench:conformance:run` after.

#### Process model

A timed run is **several processes of one runtime**, started one at a time by `bench.ts`, because rows
timed back to back in one process moved each other's numbers:

| Process | Script | Holds | Does |
| --- | --- | --- | --- |
| orchestrator | `bench.ts` | no engine, no corpus | starts the others one at a time and awaits each; pools the timings; writes the report |
| pre-flight (one) | `bench_preflight.ts` | the corpus + every implementation | runs every row once per file untimed, grades the run's standing claims (no tsv crash, perf coverage, the conformance pins, byte parity between tsv's bindings), writes each group's timed file set and a snapshot — then exits |
| row (one per row per pass) | `bench_row.ts` | ONE engine + that row's file set | warms, times its sweeps, reports, exits |

- **Load nothing into a row's process but what the row calls.** An init probe of another export, or of
  the row's own under another option, runs through the call sites the row is about to be timed on:
  scope it by `InitScope` (`lib/types.ts`).
- **Don't build in this checkout while it runs**: every pass loads the artifacts from disk again, and
  one whose bytes are not those pre-flight graded ends the run.
- **A failed child ends the run** with no report written, and the
  orchestrator prints the command that re-runs it alone against its
  spec. The run's directory is then KEPT (its spec and file set are what that command reads);
  `npm run bench:clean` removes it.
- **A child's Deno permissions** live in one place, `lib/bench_child.ts`: Deno hands a child none of
  its parent's, and a timed row's process may neither spawn nor reach the network. `smoke` loads every
  engine in one process, so its own list, in the root `deno.json`, needs the same change.

### Compile bench

`npm run bench:compile` (Node only, on demand; ../../docs/tasks.md §`bench:compile`) times the
bench's pinned Svelte, stock, against the same Svelte with tsv's parse swapped in (`lib/svelte_swap.ts`),
through the process model above. Not a leg of `bench`, `bench:perf`,
`bench:compose` or `check`, and nothing tsv.fuz.dev reads. The swap refuses a Svelte its adapter was
not read against, so a Svelte bump breaks it until `ADAPTER_SVELTE_VERSION` moves
(../../docs/benchmarks.md §Canonical baseline is coupled). Its output parity is
`npm run compile:via-tsv`'s to grade.

### Harvests

A harvest writes a corpus cache under the gitignored `benches/js/.cache` and grades its size against
an exact pin. It is stamped with its inputs (`lib/harvest_stamp.ts`) and skips when none moved. **Pass
`--force` after changing harvest or grading logic**, which the stamp can't see.

**Two groups, because the corpus VIEWS decide who needs which cache.**

- `bench:pins:suites` is the conformance view's: the suite caches plus the CSS reject pin. Every leg
  warn-skips an input it can't see, so it can stand ahead of `npm run conformance` as the
  pin-freshness preflight: `check` re-derives none of these counts.
- `bench:harvest:svelte-styles` is the perf and gates views': it FAILS on a missing snapshot
  collection, so `conformance` runs it later, beside the corpus legs that read its cache.
- `bench:perf` chains the second alone and `bench:conformance` the first alone; `bench:harvest` runs
  both.

**A pinned count is a claim about the whole corpus**: load a count over one language through
`load_pinned_language_corpus` (`lib/corpus.ts`), not a bare `CorpusLoader`, whenever the number coming
out is compared to a constant. Spelled as a plain "allow missing", the grade reads a short corpus and
reports it as a moved pin.

**A stamp records every checkout its grade READS, not the one it is named after.**
`CSS_REJECTS_PIN` and `SVELTE_REJECTS_PIN` each read checkouts their names don't show. A contributor
left out leaves the stamp reading fresh over a corpus that moved under it.
`gate_counts_test.ts` grades that each pin names AT LEAST one checkout, which
structurally cannot see a missing second — so the stamp's `checkouts` table
(`lib/harvest_stamp_table.ts`) and `GATE_CHECKOUT_IDS`' `pins` list are kept in agreement by hand.
A grade that loads a view also stamps the loader's filters and that view's entry list, ORDER included,
so keep the order `corpus_entries()` returns stable.

Run the suites group standalone
after a `../wpt` / `../test262` / `../svelte` / `../prettier` update — and EXPECT a
pinned count to trip after a source pull
([../../docs/gate_counts.md](../../docs/gate_counts.md)): re-pin in
`lib/gate_counts.ts` deliberately, and re-record the commit there.

### Report files

Each runtime saves to `benches/js/results/` as timestamped files plus a committed
`report.<runtime>.{json,md}` pair, generated and never edited by hand. The conformance surface writes
`report.conformance.node.{json,md}` instead, which `bench:compose` does not fold. To
publish to tsv.fuz.dev, run `npm run update-benchmarks` in `../tsv.fuz.dev` — its copy list names
these files exactly, so renaming a report artifact means updating that script in the same change.

**The report's shape has a mirror.** Its fields are documented on the types in `bench.ts`. A field
added, removed or given another meaning bumps `REPORT_SCHEMA_VERSION` there (the combined report has
its own in `compose_reports.ts`) and is a change to `src/routes/docs/benchmarks/benchmark_data.ts` in
`../tsv.fuz.dev` too, which degrades on an older report and so drifts silently.

**tsv's rows are named for the packages' API.** `tsv` (the native binding) and `tsv-wasm` are each
package's default call: the span-only parse in the
`parse/*` groups, the format in the `format/*` groups. So a row is identified by `group` + `name`,
never `name` alone. A variant is named for what it adds: `+locations` for the option, `-internal`
for the bench-only parse that hands JS nothing. Third-party rows read the same way: the package's
name for its default call, a suffix for an option (`rsvelte-parse-skip-expr-loc`).

**Reading a report:**

- **Statistics pool a row's passes** (`lib/bench_pool.ts`): the mean is the passes' own means weighted
  equally, each pass cleaned of outliers on its own, and `cv` includes the variation between
  processes. `drift` is one pass's, never pooled, and `pass_spread` is how far the passes sat apart.
- ⚠ A longer `BENCH_DURATION` is NOT the answer to an unstable row: a
  drifting row's mean keeps moving with n, and at most sample counts the cleaner erases the
  disclosure entirely — re-run the runtime, and read the raw fields.
- **Null timing is not exclusive to a coverage-only report:** a coverage-only ROW (`rsvelte-fmt`,
  `markup-fmt-wasm`) carries null stats inside an otherwise fully-timed perf report. A consumer
  reading `entries[]` as speeds must skip a row with null `ops_per_second`, not treat it as a zero.
- **A tool that failed to load is absent from every table.** Only the JSON's `unavailable` says so.
  `canonical` (the oracle) and tsv's own `native` + `wasm` are never there: they are REQUIRED, and a
  load failure in one stops the run.

**Adding or removing a row or a tool** touches more than its wrapper in `lib/`:

1. the exact pin in `package.json`, and its slot and rows in `lib/implementations.ts`, the one
   registry
2. a probe at init that the wrapper still reports a rejection (`lib/reject_probe.ts`), and for a
   formatter that the pinned layout config landed (`lib/format_config_probe.ts`)
3. the lists in `lib/report.ts`: `DISPLAY_ORDER`, `COMPARISON_SECTIONS` or `COMPARISON_EXCLUSIONS`,
   and for a parse row `PARSE_PAYLOAD_TIERS`. A row missing from one only warns at init, and a missing
   comparison cell looks like nothing. A coverage-only row with no `COVERAGE_ONLY_REASONS` entry
   fails.
4. the curated payload-matched lines in `generate_summary_report`, which nothing checks: most rows
   have no payload-matched partner, but consider each
5. `SURFACE_DISCLOSURES` in `bench_preflight.ts`, for a row the conformance surface drops or carries
   alone; a stale claim there fails the run
6. `RUNTIME_SCOPED_ROWS` in `lib/runtime.ts`, for a row only some runtimes have
7. for a tool that ships a binary, its size row in `lib/binary_sizes.ts`, with a `JS_BUNDLES` entry
   and a module under `size_bundles/` when JS ships beside it. Nothing checks this: a tool left out is
   missing from the size table with no warning.
8. its entry in ../../docs/benchmarks.md §Implementations and §Binary size reporting, and any fairness
   caveat

## Artifact Freshness Guard

The tasks that skip the rebuild (`:run`, and `smoke`) refuse to measure a binary older than its
sources (`lib/check_artifact_freshness.ts`), and name the task that rebuilds it.

- `BENCH_STALE_OK=1` downgrades a _stale_ artifact or install to a `⚠` warning. A _missing_ one stays
  fatal, and so does a native library the PGO stamp doesn't name, which would publish a plain build
  as the profile-guided one.
- **Rebuild with the named task, not a bare `cargo build`**: only the build tasks stamp the artifact, and
  cargo can leave an up-to-date one with its old date.
- **After a toolchain change** (wasm-pack, wasm-opt, rustc), force the wasm builds with
  `TSV_BUILD_FORCE=1`: they skip when no source moved (`scripts/run_if_stale.ts`), and no mtime shows
  a toolchain.
- The npm package tests' `:run` tasks have the same guard over the staged packages
  (`scripts/check_staged_freshness.ts`).
- A new artifact's path comes from `lib/tsv_artifacts.ts`, which the loaders, this guard and the size
  table all read, so what is checked is what is loaded. The crates that make an artifact stale are
  `lib/crate_lists.ts`'.

## Known Issues

Each is an environment's or a tool's fault that can read as tsv's.

- **Corpus SAFETY robustness under `--all` load.** The check is differential, so each side can fail in
  one direction only. A corrupted native output would fabricate a loss: every finding is therefore
  re-run in place and must reproduce byte for byte. An empty prettier output, which it returns
  intermittently under load, would mask one: it is an error, never a comparison. There is deliberately
  **no retry** anywhere: a flaky oracle must stay loud.

  **Triage:** a SAFETY finding reproduces by construction (two in-run native runs
  agreed), so treat it as real; confirm root cause with the **native CLI**, which is deterministic, and
  diff semantic chars vs prettier. Pass the file's text (`cargo run -p tsv_cli format --stdin --parser
  <lang> < <file>`): given a path, `format` rewrites the pinned checkout's file in place. A `native
  format nondeterminism` or prettier-miss **error** is the environment acting up —
  re-run to clear it, and investigate if it persists. For "did my change regress?",
  diff the sorted `.safety[].path` lists before/after (a real regression is a _new
  path_, not a count bump); a change scoped to one printer/crate can't lose content
  in unrelated languages.
- **Parse benchmark overhead**: the transfer — the tape written, handed over and decoded —
  not parsing, dominates tsv's default parse rows (the report's
  **Transfer overhead** line). Use `tsv-internal` (Deno) or
  `tsv-wasm-internal` for raw parse speed, and [§Diagnostic scripts](#diagnostic-scripts) to split the
  rest.
- **A native addon that faults the host process kills the whole run**, not one file's score: no
  skip list can screen a fault whose trigger is heap-layout dependent, and a row cannot be scored
  past it. Every native parse row runs on the conformance corpus — yuku's included — so on a bump
  of a native third-party parser, re-probe that corpus in a child process before
  `npm run bench:conformance`; for yuku, test262's
  `language/identifiers/part-unicode-*-{,class-}escaped.js` family (long braced-escape
  identifiers) is the shape to probe first.
- **The oxc WASI binding's `errors` getter is CONSUME-ONCE.** On
  `@oxc-parser/binding-wasm32-wasi`, the first access to `result.errors` returns the
  real error array; every later access returns `[]`. A double-access check
  (`result.errors && result.errors.length`) therefore never fires, and invalid input
  counts as parsed — a fabricated 100% coverage row.
  Rule: read getter-backed napi-WASI result fields **once into a local**.
  The guard behind the rule is `bench_preflight.ts`'s `check_variant_parity`, which compares each pair
  of rows that share an engine file for file: a different accept set warns. ⚠️ **For tsv's own pairs,
  and for `oxc-parser-raw` ↔ `oxc-parser` (one parse over two transfers), a difference in output bytes
  is FATAL.** Under Node and Bun, tsv's is the standing correctness check on the addon the npm packages
  ship.
- **The oxc WASI binding has its own pin**, `force_installed` in `package.json`, moved with
  `oxc-parser`'s after a probe of the CANDIDATE on every runtime (../../docs/benchmarks.md §Updating
  dependencies — a bare import resolves the INSTALLED binding and so always passes). Hold it back if
  Node or Deno fails. Bun takes another entry, which can fail to load alone
  (`this.bridge.setLastError is not a function`): the row is then absent from Bun's report, which is
  accepted. While the two pins differ, that pair's accept-set warning can be an engine change rather
  than a binding bug.
- **TypeScript canonical parser**: acorn-typescript fails on some modern syntax, and those files are
  skipped. The reverse, a file tsv fails that acorn accepts, is tsv's to explain: triage it with
  `skip_triage.ts`, which lists the sanctioned ones and the known gaps.
- **prettier-plugin-svelte verbatim fallback**: when the embedded formatter throws on
  any construct in a `<script>` block, the plugin emits the whole block verbatim — a corpus diff on
  such a file is prettier's error fallback, not a real style divergence. See
  ../../docs/conformance_prettier.md §Tooling for the triage procedure. The fallback
  is also a silent NO-OP, which in the bench would hand prettier or oxfmt a free file.
  `PRETTIER_DEBUG` turns it into a throw: the corpus tasks set it, and both wrappers do at init
  (`lib/reject_probe.ts` `surface_embedded_format_errors`).
- **oxfmt × Deno timer interaction**: under an affected Deno, once `oxfmt.format` has run, the timer
  wheel fires one more `setTimeout` callback and then stalls every later timer. No process of the
  bench awaits a timer after an oxfmt call. Keep it that way: a `setTimeout`-based wait added to the
  pre-flight or a row's process would hang there.
- **wasm-opt** takes its feature flags by name in `crates/tsv_wasm/Cargo.toml` and rejects an
  instruction whose feature isn't named, so a target feature added to `.cargo/config.toml`'s
  `rustflags` is added there too.

## Diagnostic scripts

These live under `diagnostics/`, each
module's own doc comment the full reference (rationale, findings, exact run
command). Run them from the repo root: `node benches/js/roots/<script>.ts`, but for
`facade_probe.ts` and `biome_heap_probe.ts`, run as they are under each runtime they name.

- **How big a corpus or a candidate collection is**: `corpus_stats.ts` (`npm run corpus:stats`)
- **Which files tsv fails to parse that the canonical parser accepts**: `skip_triage.ts`, over any
  directory
- **What a parser accepts that it should refuse**, which coverage can't show: `npm run
  css:over-acceptance` and `npm run ts-repo:over-acceptance`, profiles where lower is better, not gates
- **tsv against oxc-parser on test262**: `test262_compare.ts`
- **Is a divergence from prettier tsv's alone, or do biome and oxfmt agree**: `biome_oxfmt_diff.ts`
- **Where a parse row's time goes**: `wasm_json_probe.ts` (parse vs materialization), `facade_probe.ts`
  (what the packages' facade costs; `--transfer` splits the tape route), and across tools `npm run
  transfer:split`; the decoder against `JSON.parse` is `npm run tape:bench`
- **A small change in WASM format time**: `wasm_format_probe.ts`; **WASM memory high-water**:
  `wasm_memory_probe.ts`
- **Whether biome's leaked wasm heap moves its timings**: `biome_heap_probe.ts`

**Any diagnostic that loads the whole implementation set needs BOTH tsv artifacts built,
and fresh** — the native binding *and* the `pkg/all/nodejs` WASM bundle. The
over-acceptance tasks build what they need themselves; before `wasm_json_probe.ts` run
`npm run build:bench:pgo`, since the split it prints is the bench rows'. `skip_triage` loads the comparison
tools' engines instead (`npm run build:napi:corpus` first).
