# Benchmarks

> What the published tsv benchmark numbers measure — and what they don't.

The harness itself — commands, corpus views, freshness guards, report files — is
[../benches/js/CLAUDE.md](../benches/js/CLAUDE.md). This doc is the reference
half: measurement fairness, the implementation catalog, binary sizes, and the
dependency / oracle-pin ritual. Profiling methodology for tsv's own code is
[performance.md](performance.md).

## Fairness caveats

Things the published numbers measure that aren't quite what they look like.

- **Single-threaded, per-file (universal).** The harness times one file at a
  time, sequentially (`await`ed in order, no `Promise.all` over files), so the
  numbers are per-file single-core latency, not multi-core batch throughput.
  Per-file compute is single-threaded for every impl: tsv (FFI, N-API + WASM) pulls in
  no threading crate (`rayon`/`num_cpus`/`threadpool`/`crossbeam` absent from
  every `Cargo.toml`; the workspace's `tokio` is dev/debug-only, outside the
  shipped `tsv_ffi`/`tsv_napi`/`tsv_wasm` chain); prettier and `svelte/compiler` are
  single-threaded JS, and `oxc-parser.parseSync` a synchronous native N-API call, one
  parse on one thread. The lone nuance is `oxfmt`,
  whose programmatic `format` is an async napi call that may run the native work
  off the JS thread (its `tinypool` dep is CLI-only — `dist/cli.js` — not in the
  `format()` path); still one thread of compute per file, each call awaited before
  the next, so no fan-out is exploited. Multi-core batch throughput (a CLI
  formatting many files at once, which most of these tools, tsv included, could
  provide) is deliberately excluded — a different benchmark.
- **Different tools produce different output — speed is not conditioned on
  correctness.** The timed work is "produce _this tool's own_ formatting," not
  "produce the same bytes," and no two of these tools emit identical output.
  Every formatter IS configured to the same layout targets as far as its options
  allow — printWidth/lineWidth 100, tabs, single quotes, no trailing commas:
  prettier (`canonical.ts` `PRETTIER_OPTIONS`), oxfmt (`oxc.ts` `OXFMT_OPTIONS`),
  biome (`biome.ts` `applyConfiguration`), dprint (`dprint.ts` `setConfig`;
  `quoteStyle: preferSingle` is the faithful analogue of prettier's
  `singleQuote: true`, which likewise switches quotes to avoid escaping, and
  `trailingCommas: never` fans out to each of dprint's per-construct keys), malva
  (`malva.ts`), markup_fmt (`markup.ts`, whose embedded script and style go
  through the dprint and malva configs above), and rsvelte-fmt (`rsvelte.ts`).
  Unmatched defaults (biome's width is 80; oxfmt and biome default to double
  quotes) would make rows wrap/rewrite different amounts of code, conflating
  config with engine speed.

  **Every formatter whose config can move a ratio proves its pins actually
  LANDED** — the four timed alternatives (oxfmt, biome, dprint, malva) *and*
  `prettier` itself, which matters most: it is the DENOMINATOR of every published
  `Nx` and the oracle `corpus:compare:format` grades tsv against, so a silent drop
  there moves every ratio in the report and manufactures thousands of false
  divergences (verified: renaming prettier's four options drops its output to
  2-space indent, double quotes, width 80, with no throw and no warning through the
  API). rsvelte-fmt is exempt as a coverage-only row — its config can't move a
  ratio; markup_fmt, also coverage-only, runs the probe anyway, since it shares
  the dprint host's diagnostic channel. A silently-ignored key produces exactly
  that conflation with nothing in the report to show it: dprint and malva fail
  init on a non-empty `getConfigDiagnostics()`, while biome's
  `applyConfiguration` and oxfmt's per-call options bag accept an unknown key
  with no throw and no diagnostic (verified — biome then falls back to width 80 + double quotes + trailing commas, oxfmt to
  spaces + double quotes + trailing commas), so the check is behavioral, and every formatter
  row runs it (a clean dprint/malva diagnostic list proves a key recognized, not its
  value landed): `init` formats a probe source whose output differs under each pinned option and
  reads the answer back (`lib/format_config_probe.ts` — one probe set and one grader
  for every tool, so they can't drift on what "landed" means). **Per LANGUAGE**, not
  per tool: biome's config is a stack of per-language sections
  (`javascript`/`css`/`html`), each feeding a different row, so a TypeScript-only
  probe would prove one section and leave the CSS and svelte rows free to un-pin
  silently. The svelte probe doubles as the only guard on biome's
  `html.experimentalFullSupportEnabled` — without it biome returns only the formatted
  `<script>` for `.svelte` (an EMPTY string for a script-less file), which the timed
  row would otherwise score as a successful format. The width is graded from BOTH sides
  — a line that must stay whole at 100 and one just over 100 that must break — because
  a fallback to a WIDER default (dprint's 120, for a misspelled global `lineWidth`,
  which dprint's config diagnostics do not report) breaks nothing the first can see.
  The `<script>` / `<style>` body indent prettier-plugin-svelte applies by default is
  pinned where a tool defaults it off (biome's `html.formatter.indentScriptAndStyle`,
  markup_fmt's `scriptIndent` / `styleIndent`) and graded by a shared embed probe
  (`EMBED_PROBE_SOURCE`), since a flush body gives every embedded line two more columns.
  Two non-layout keys are pinned too, grammar inputs biome alone refuses unconfigured
  and a project using the syntax would turn on in its own config (prettier and tsv parse
  it unconfigured): `css.parser.tailwindDirectives` (Tailwind's `@apply` / `@theme` /
  `@custom-variant`) and `javascript.parser.unsafeParameterDecoratorsEnabled`
  (TypeScript's parameter decorators). Each reaches the svelte row too, through its
  `<style>` / `<script>`, and changes no output on code without the syntax. The layout
  probes can't see a parser key, so init formats one probe per key and row that fails
  to parse with it off. biome's project is opened with NO path: from 2.6, a project
  opened at a rooted path drops the parser keys while the formatter keys still land.

  A tool whose pins stop landing goes ABSENT, the option and language named in the
  report's `unavailable`, rather than publishing a number produced at some other
  tool's defaults. `prettier`'s failure STOPS THE RUN instead — the same rule: a
  failed self-check withdraws whatever the bad config contaminates, and the baseline
  has no row to withdraw, since every other row is a ratio against it. An option
  matching the tool's own default is unfalsifiable this way and is pinned to catch an
  upstream DEFAULT change: biome already indents with tabs, and oxfmt's width default
  is already 100 (its probes do prove tabs, quotes and the trailing comma, and the
  svelte one proves the options reach its bundled-prettier fallback).

  `prettier` is the reference and `oxfmt` also targets prettier conformance, so
  `prettier` vs `oxfmt` is the closest to a same-output race; `tsv` tracks prettier
  closely but _intentionally diverges_ in documented cases (the
  `_prettier_divergence` fixtures / the `conformance_prettier*.md` family; its
  `corpus:compare:format` match rate is measured separately — not here); `biome`
  formats to its own style.
  Because residual layout decisions still differ, a format ratio is partly an
  output-shape difference, not pure engine speed — and nothing here verifies
  output validity, so a formatter emitting subtly wrong output fast would "win."
- **The format headline is cross-tier (native Rust vs JIT JS).** The `format`
  baseline is `prettier` (JS) and the flagship `tsv` row is the native binary
  (AOT Rust — FFI under Deno, the N-API addon under Node/Bun) — a fair "what you get replacing prettier with tsv" number, not a
  language-neutral algorithm comparison. The same-tier reads are WASM-vs-WASM
  (`tsv-wasm` vs `biome-wasm` vs `dprint-wasm` vs `oxc-parser-wasm`) and
  native-vs-native (`tsv` vs `oxfmt`/`oxc-parser`); compare within a tier before
  attributing a gap to the formatter rather than the runtime.
- **Format groups include parse time.** Every formatter parses internally before
  printing, so format ratios are partly parser ratios. The numbers answer "how
  fast can X format my file end-to-end," which is what users care about.
  Documented in the report footnotes.
- **Representativeness.** The perf corpus is real-world code only
  (fixture suites live in the `gates`/`conformance` views — [corpus
  views](../benches/js/CLAUDE.md#corpus)), read from the pinned `fuzdev/corpora`
  snapshot (the report's `corpus_snapshot` names the one commit; each source's
  `repo` names the upstream it vendored), and each collection placed on it is
  third-party (manifest `origin: third_party`): the Svelte framework, community Svelte libraries
  and tools, CSS frameworks, and TypeScript other formatter benchmarks compare on. The
  author's own code is deliberately absent — it stays in the correctness gates' views
  and is held out as the training input the PGO policy below requires to be disjoint
  from what is measured. The report discloses its composition by manifest
  `origin` (`corpus_by_origin`). Throughput tracks the syntactic mix of
  _this_ corpus, so ratios are "N× on this corpus," not universal. CSS is the
  thinnest sample: most Svelte-ecosystem CSS is authored inside `.svelte` `<style>`
  blocks, and the standalone files are mostly CSS-framework source (daisyUI,
  Skeleton, Open Props), so the corpus adds the `svelte_styles` harvest — those
  blocks extracted and concatenated per snapshot collection into naturally-sized files. Those harvest
  bytes are also timed inside the svelte rows (rows are never summed, so this is
  disclosure, not distortion), and CSS per-file ratios stay the noisiest.
  The harvest dedents each block by the one level it carried inside `<style>`, so
  the concats read as standalone CSS and measure the same already-formatted
  steady state the standalone `.css` files do.
- **PGO (the bench measures what ships).** The native binaries the
  `@fuzdev/tsv` platform packages ship — the `tsv` CLI and the N-API addon —
  are profile-guided: each trained as itself on its target over the author's
  own collections of the snapshot, rebuilt with the profile and LLVM's
  cost-benefit inliner off, and gated byte-identical to a plain build
  (`scripts/pgo/pgo.ts`). Native-only — the WASM packages are not. **Every
  native tsv row in the report measures a profile-guided build** — the FFI row
  under Deno and the N-API rows under Node and Bun, `+locations` included (and
  `-internal`, Deno's alone) — under the same row names; there is no plain twin row. The policy:
  **(1) measure what ships** — the N-API rows load the addon the shipped
  pipeline builds (`npm run build:bench:pgo` runs that pipeline, every gate but
  the depth one). The C FFI ships in no package, so its library is profile-guided
  by the same recipe as a third training world: trained as itself, in process
  through the bench's own FFI wrapper (every export on every file: the JSON
  parse, the tape route the row times, `parse_internal`, format), since a profile applies only to the build it was trained on — neither
  the CLI's (another feature set) nor the addon's (another profile) reaches it.
  The two size-only FFI subset builds (`tsv format (ffi)`, `tsv parse (ffi)`)
  stay plain: no row times them, and each would need a training of its own.
  **(2) disclosed** — the report's `native_build` hashes the library the native
  rows actually loaded and calls it profile-guided only when the PGO stamp names
  those bytes (the bench and smoke also refuse `TSV_FFI_PROFILE`, which would load a
  plain build), and names each binding's library and profile, what each profile
  was trained through and on, and whether the run's corpus holds none of the
  training's collections; the `.md` reports carry it as
  the **Native build:** line, and each tsv native size row says which build it is
  (`binary_sizes[].build`, `pgo` | `plain`). **(3) disjoint training corpus** —
  trained on a corpus disjoint from the measurement corpus, so a published
  number is never train-on-test (the profile generalizes, so disjointness costs
  nothing) — the author's own collections, which the perf view leaves out for
  exactly this, and which `native_build.disjoint_from_timed_corpus` checks by
  collection name against the corpus the run loaded. **(4) byte-identical** — PGO changes code
  layout, not output. That is the contract, and the only one: the OUTPUT is
  gated byte-identical to a plain build's, while the profile and the binary's
  own bytes may differ from one training to the next (address-keyed and
  per-process-seeded tables count differently each run), so two builds of one
  commit are equivalent, not identical — which is why the composed report flags
  siblings that measured different builds (`mixed_native_build`). Fairness
  framing: against the JS reference tools PGO partly *closes a gap* (V8's JIT
  already does profile-guided runtime optimization for free); against native
  AOT competitors shipping standard release builds it's a build-config advantage
  they don't take — fair to report as "what tsv ships vs what they ship,"
  disclosed so a native-vs-native read isn't mistaken for same-build-config.
  Never mix a PGO or instrumented binary into a regression anchor series:
  `npm run perf:ab` builds plain release drivers on both sides and stays the
  regression instrument, so a measured change is the source's, not a training
  run's. The plain-vs-PGO delta, measured once with its method, lives in
  [performance.md §Profile-guided builds](performance.md#profile-guided-builds).
- **Conformance-surface semantics (`BENCH_CORPUS=conformance`).** Parse-only by
  design, and the committed surface is **coverage-only** (per-tool preflight
  parse success over the fixtures-only conformance corpus) — the timed phase is
  skipped, so there is no committed throughput. The **Svelte** set has the
  `svelte/compiler`-rejected files removed, so Svelte coverage reads as fidelity
  on *valid* Svelte (svelte/compiler → 100%, the oracle) rather than raw success
  over the suite's deliberately-invalid error fixtures; a *higher* number is
  better, not "more permissive." The **tsc corpus** is filtered the same way and by
  the same argument, with tsc as the oracle that decides validity (its parser AND
  its `.errors.txt` baselines must agree) — and `tsc` is a row on this surface, so
  on that corpus it reads 100% by construction. The **prettier suites** are what
  Prettier's own harness calls valid — its marker files, front matter, spec files
  and the fixtures each directory's `format.test.js` declares rejected by every
  spec-grammar parser are out (`benches/js/lib/prettier_fixtures.ts`), as are the
  `.js` fixtures Prettier's babel parser reads as JSX, out of scope for every parser
  on this surface (`bench:harvest:prettier-jsx`) — and the JS and TypeScript suites
  are parsed module, then script on a rejection (approximating the module-then-CommonJS
  retry of Prettier's own parsers; a `.mjs` / `.cts`-style extension fixes the goal
  instead, as it does for them), each per-source cell disclosing how many files only
  the retry accepted (`script_only`). The verdicts are Prettier's, not the spec's: its
  parsers run with lenient options (a top-level `return` passes), so a few kept JS
  fixtures are no strict ECMAScript — the known ones are named in
  `prettier_fixtures.ts`. The **remaining CSS** (the wpt harvest and Svelte's test
  stylesheets) keeps the full set — parseCss is lenient, so it is no validity oracle.

  Because those corpora answer different questions, the report splits each group's
  coverage **per corpus source** under the aggregate line. Read the source rows: a
  TypeScript parse gap is tenths of a point on a group that is mostly test262, and
  an oracle's 100% is not an achievement. The axis coverage cannot show at all —
  over-ACCEPTANCE — has a tool per surface, both read inverted:
  `diagnostics/ts_repo_over_acceptance.ts` (`npm run ts-repo:over-acceptance`)
  over the files tsc's parser rejects, and `diagnostics/css_over_acceptance.ts`
  (`npm run css:over-acceptance`) over the files `parseCss` rejects.

  The conformance report itself carries one view of that axis for `parse/typescript`: the
  **must-reject tables** (`rejection_by_source`), how many of each reject set's inputs each
  row refuses, graded untimed by a pre-flight pass of their own and kept apart from the
  coverage tables, never blended into one score (`lib/reject_sets.ts`). Two sets, each
  chosen by metadata rather than by any row's verdict, both pinned (`docs/gate_counts.md`)
  and neither ever loaded as corpus, where a must-reject file would score every parser that
  rightly refuses it:

  - **test262's parse negatives**, read at their declared goal and behind `"use strict";`
    where the test is strict-only. They mix early errors in with grammar errors without
    saying which is which, so a parser that defers early errors — tsv by design, oxc and
    yuku at their defaults — refuses only part of the set.
  - **the tsc-corpus rejects**, the test cases tsc's own parser refuses, where the `tsc`
    cell is 100% by construction.

  The conformance-only `oxc-parser+semantic` and `yuku+semantic` rows turn on those tools'
  opt-in semantic passes (`showSemanticErrors`, `semanticErrors`). On test262's negatives
  both refuse every input but the regular-expression pattern errors, which neither
  validates, so their two cells can tie exactly. They accept fewer files too, mostly on the
  tsc corpus: its files are chosen by tsc's parser, not its checker, and most of the files
  the passes refuse there hold an error tsc's checker reports as well — a correct refusal
  the coverage cell counts as a miss.

  The ad-hoc timed variant (coverage flag unset) times the all-tools-pass
  intersection — an adversarial
  corpus's "easy" subset (`BENCH_MODE=union` audits what it hides). test262 files
  are parsed at the goal test262 **declares** (`SourceFile.goal`, from the
  harvest's per-file `module` flag → `module`, else **sloppy** `script` — strict only
  via the file's own `"use strict"` prologue): tsv routes through its bindings' goal
  axis (FFI a `u32` code, N-API a trailing source-type
  string, WASM the same trailing string), acorn takes `sourceType: goal`, oxc an
  explicit `sourceType` (passed on EVERY call, `module` when the file declares none:
  left unset, oxc infers the goal and reads an import-free `file.ts` as a script, where
  every other row parses an untagged file as a module) — so a script-goal `await`-identifier test is scored valid
  against every tool rather than counted as a module-goal failure. Only the
  conformance-coverage preflight is goal-aware — the perf surface has no test262. This surface
  also hands a `.js` / `.mjs` / `.cjs` file to the parsers with a JS mode (tsv, oxc, yuku, swc)
  **as JS**, in the coverage and must-reject sets alike: read as TypeScript, valid sloppy JS is
  refused for TypeScript's own rules (swc's and oxc's semantic pass on `with`, a `var` sharing a
  function's name). acorn-typescript has one grammar for both, and so has tsv's C FFI row, which
  takes no dialect; tsc's JS kind reaches the same verdicts. The perf surface reads every file as
  TypeScript. The tsc corpus deliberately
  carries NO goal: tsc's module-vs-script reading is a semantic classification,
  not the ES `sourceType` switch, and mapping one onto the other scores a parser
  for syntax tsc itself accepts either way (`benches/js/harvest_ts_repo.ts`
  carries the measurement). The goal-aware per-test differential is
  `diagnostics/test262_compare.ts`; the graded pass/fail gates remain `tsv_debug
  test262` / `conformance:svelte-fixtures` — this surface measures coverage, it
  doesn't replace them.
- **Measurement-shape asymmetries (small, mostly self-cancelling).**
  (a) Every `tsv` FFI format call UTF-8-encodes the input and decodes the output
  back to a JS string (`lib/ffi.ts`, through persistent grow-only staging
  buffers, so the boundary cost is the encode/copy itself, not per-call
  allocation); `tsv-wasm` marshals strings across the JS↔WASM boundary. prettier
  pays no such tax — so the published `tsv` / `tsv-wasm` format numbers are
  _conservative_ (the parse analogue is the gap between `tsv-internal` and `tsv`'s parse row).
  One nuance cuts the other way: the persistent buffers amortize across the warm
  loop, so a cold one-shot consumer pays a first-call allocation the warm
  per-call figure doesn't include — negligible next to process/module startup,
  but the warm number is a warm number. That binding is also the one piece of
  marshalling glue in the table the harness AUTHORS: `lib/ffi.ts` is written for
  this bench, and no npm package ships the C FFI. Under Node and Bun the native row
  is the shipped N-API addon, which is the row the site's headlines read.
  (b) The async impls (`prettier`, `oxfmt`) are `await`ed per file
  (`sweep` in `benches/js/bench_row.ts`, through `task.run_async`), carrying a per-file microtask cost the sync impls
  skip. The opt-in **`tsv-forced-async`** control row (`BENCH_FORCED_ASYNC=1` —
  the same native engine routed through the awaited path) quantifies it: the
  delta is within run-to-run noise even on a sub-ms-per-file engine, so the async
  impls' gaps vs `tsv` are engine differences, not harness tax. Scope caveat: the
  control models a *microtask* await (prettier's shape); `oxfmt`'s async is a
  napi promise whose native work may hop off the JS thread, which is part of
  oxfmt's binding boundary — the same way tsv's row includes its FFI boundary —
  not engine time, and this control doesn't isolate it. Off by default: a
  noise-level delta would only add a confusing duplicate-`tsv` row and spurious
  regression-baseline flags. It is a control, not a real sync row, because
  `prettier` and `oxfmt` are async-only — the tax can be measured, not removed.
  (c) Task return values are discarded uniformly for all impls; the FFI/WASM/async
  boundaries block dead-code elimination, so no impl's work is optimized away.
- **tsv's rows call the packages' published API, not the engine exports beneath
  it.** Every tsv npm package publishes through one hand-written facade
  (`crates/tsv_wasm/npm/api.js` + `api_parse.js`): per call it checks the source is
  a well-formed UTF-16 string, reads the options bag and wraps the product in an
  `{ok: true, …}` result, and its `parse_<lang>` takes the tape route — the engine's raw
  `parse_tape_<lang>` lays the span-only wire down as the binary tape and the generated
  decoder builds the tree from it ([tape_format.md](tape_format.md)); a row unwraps the
  result as a consumer does, throwing a failure as its rejection. The `tsv` / `tsv-wasm`
  rows and their `+locations` siblings time that facade over each binding
  (`lib/tsv_api.ts`), wired as the package's `./parse` entry wires it — so a row is
  the call a consumer makes (`parse_<lang>(source)`, `parse_<lang>(source,
  {locations: true})`, `format_<lang>(source)`) and pays its own front door, as
  every third-party row pays its package's. The `-internal` rows stay on the raw
  export: bench-only, published by no package, behind no facade. The native one is
  Deno's alone: the C FFI compiles `parse_internal_*`, while the N-API addon the
  Node and Bun rows time is the shipped one, built without `tsv_napi`'s `bench`
  feature, so those runtimes report `tsv-wasm-internal` and no `tsv-internal`. The bench builds those
  tables by hand, so each binding's init asks, untimed, that the row's parse runs through
  the tape export — and, over the C FFI, which also emits the JSON wire, that it returns the
  tree `JSON.parse` makes of that wire, key order included, its regex and BigInt literal
  values spelled as the wire spells them (`lib/tape_probe.ts`); a wiring
  that took another route would otherwise be timed under the tape route's name.

  Three distances from an installed package remain, each deliberate. The facade is
  imported from the source tree — the files the packages stage verbatim, not a
  staged copy. The WASM rows run it over the runtime's own wasm-bindgen target
  (`deno` / `nodejs`) where `@fuzdev/tsv-wasm` ships the `web` target's glue: the
  same engine and the same facade, and the bench's build adds the `bench` feature's
  `parse_internal_*`, which the `-internal` row needs and no package compiles. And under Deno the native row is
  the C FFI, which no package ships, so the facade over it is the one tsv would
  publish — taken so `tsv` means the published API over the runtime's native
  binding under all three runtimes.

  `diagnostics/facade_probe.ts` prices each of these: the row against the flat
  exports per binding, operation and language, and the staged `@fuzdev/tsv-wasm`
  entry against the row. The facade's cost is a fixed amount on the order of a
  hundred nanoseconds a call plus one O(source) step — `String.prototype.isWellFormed`,
  which a runtime answers at once for a one-byte string and scans for a two-byte one
  (a source holding any character outside Latin-1) — so its share is largest on the
  fastest operation, format, and under the runtime whose scan is slowest. That is
  Node: there the facade reads one to three percent of a format sweep and about half
  that of a parse sweep, where under Bun and Deno, whose scan is several times
  faster, it stays under one percent of every sweep. The staged entry reads inside
  the row's own noise floor under Node and Deno and about a percent slower than the
  row under Bun, the one place the target's glue shows.
- **`tsv-wasm` is measured on the full build.** The WASM bench loads
  `pkg/all/deno` (`pkg/all/nodejs` under Node/Bun; the default both-features build — the
  engine `@fuzdev/tsv-wasm` ships, behind that target's glue, plus the `bench` feature's
  `parse_internal_*` exports, which the package does not compile) for _both_ parse and format, while subset consumers
  ship the smaller `@fuzdev/tsv-format-wasm` (no convert layer) or
  `@fuzdev/tsv-parse-wasm` (no printers). Same story natively: the perf
  row loads the full profile-guided `libtsv_ffi` (the profile-guided N-API addon under Node/Bun), while the Binary Sizes table also lists the
  `tsv format (ffi)` / `tsv parse (ffi)` subset builds (plain, no perf rows of their own
  — they exist only to size scope-matched against `oxfmt` and `oxc-parser`).
- **Intersection-corpus iteration (default).** Within each group every impl is
  timed on the same all-N intersection: the files every impl in the group
  processed during pre-flight. Ratios within a group are then apples-to-apples.
  Trade-off: one noisy impl shrinks the corpus for the whole group — if
  `biome-wasm` skips 60% of CSS files, `tsv`/`prettier`/`oxfmt` are timed on the
  remaining 40%. The Coverage section in `report.<runtime>.md` still discloses
  each impl's preflight skip rate, and `Throughput` + the `(Mf)` annotation
  reflect the iterated set, not the full corpus. **`BENCH_MODE=union`** is the
  opt-in escape hatch restoring per-impl iteration (ratios then reflect different
  file sets per impl, and `(Mf)` describes the self impl's count) — useful for
  auditing what intersection mode hides. The same holds for a file excused in
  `lib/perf_omit.ts`: an omit entered for ONE tool removes the file from the set
  EVERY row in its group is timed on, so a group's absolute throughput can move
  between two reports with no engine change behind it — a large file leaving a
  small corpus (one harvested stylesheet is a visible share of the CSS bytes)
  shifts every row's MB/s, tsv's and the canonical row's included. Ratios within
  the report stay apples-to-apples; an absolute number is comparable across two
  reports only when their iterated sets match, which `(Mf)` and the omit list are
  the record of. The report states this per group: `omissions` in
  `report.<runtime>.json` (and an **Omitted from every row's
  timed set** line in the `.md`) gives the files and the BYTES the intersection left
  out against the group's totals, and each row's failures by omit category
  (`lib/perf_omit.ts` `PerfOmitCategory` — a tool's own limit, syntax it does not
  implement, the harness's synthetic file name, a harvest artifact; no entry
  tolerates a failure of tsv's own, which a test pins). Bytes lead because a file
  count understates it.
- **What counts as an accept.** A row's coverage, and the free ride a rejected file
  would otherwise get in its timed sweep, are only as good as the wrapper's way of
  SEEING a refusal, and tools refuse in three ways: some throw, some return a tree
  beside error diagnostics (oxc, yuku, tsc), and some hand the INPUT back beside
  diagnostics (biome's `formatContent`, oxfmt's `format`). On a corpus that is
  mostly already formatted, output equal to input is the expected result, so the
  last kind is invisible unless the wrapper reads the diagnostics. Every wrapper
  therefore proves at init that an invalid source is still REPORTED through the
  call its row makes (`lib/reject_probe.ts`, at every language and parse goal the
  row is handed), and a failed probe withdraws
  the impl's rows into `unavailable`. One refusal needed switching on rather than
  reading: prettier-plugin-svelte echoes an embedded `<script>` or `<style>` it
  could not format and returns normally — in the baseline, and in oxfmt's bundled
  copy — so the harness sets `PRETTIER_DEBUG`, which turns that catch into a throw
  (`surface_embedded_format_errors`). It is read only inside the catch, so it costs
  a formatted file nothing.
- **Ratio convention (universal).** Every `Nx` in the report is **speedup form**:
  `>1` means self is faster than the named opponent. Column headers spell this
  out (`vs prettier (speedup)`, `vs Best (speedup)`). The only exception is
  `Transfer overhead` rows, explicitly labeled `parse_ns / internal_ns` (higher = more
  cost) because overhead is inherently a slowdown ratio. Every `Nx` is a ratio of
  MEANS — the right rate estimator — and each group table carries the same ratio
  over the medians beside it (`by p50`) as a reading aid: on a stationary row the
  two agree to a fraction of a percent. The means are over the MAD-cleaned timings
  and the medians over the raw ones, so where they part either one side's sweep
  times are skewed or the cleaner removed a tail the median still sees — read the
  gap beside that row's `outlier_ratio` and `cv_raw`.

  A ratio between two PARSE rows also integrates what each hands JS, so every parse
  row carries a `payload` tier in the JSON (`drop_in`,
  `drop_in_superset`, `span_only`, `own_shape`, `none` — `lib/report.ts` `PayloadTier`),
  keyed on the row in its group's language, since one row name can carry different
  products in different groups: two rows of a group are payload-matched iff their tiers
  are equal and not `own_shape`. The canonical row is `drop_in` on TypeScript and Svelte
  and `span_only` on CSS (`parseCss` emits no `loc`); tsv's `+locations` rows are
  `drop_in` on TypeScript (acorn-exact) and `drop_in_superset` on Svelte and CSS, where
  their `loc` on every positioned object is a superset of the oracle's.
- **Every row is timed in a process of its own.** A timed run is several processes
  of one runtime (../benches/js/CLAUDE.md §Process model): an orchestrator that holds
  nothing measured, one pre-flight process that loads the corpus and every tool to
  learn what each accepts and then exits, and — for every row, several times over —
  a fresh process that loads that row's one engine and its file set, warms, times
  and exits. Timed back to back in ONE process, as this bench once ran, the rows
  moved each other's numbers, and not only through leftover garbage: engines that
  share code shape each other's type feedback (prettier's svelte plugin, the
  `svelte/compiler` row and the `acorn-typescript` row all run the same `acorn`),
  the collector sizes its young generation from whatever has been allocating (and
  the rows differ by orders of magnitude there — prettier allocates heavily, a
  native or wasm tsv row barely touches the JS heap), and a wasm instance one row
  grew stays grown for the next. A forced collection between rows resets where a
  row starts, not the regime it runs in, and a fixed order turns all of it into a
  per-position effect. A process per row removes the shared state rather than
  bounding it.

  **Passes.** One process is one draw, so each row is timed in several
  (`BENCH_PASSES`, default 3) and its statistics pool them: the mean is the passes' own
  means weighted equally, each pass cleaned of outliers on its own — pooled first, the
  cleaner reads a level shift between processes as outliers and trims part of a pass
  (../benches/js/CLAUDE.md §Report files). A group's passes run back
  to back, each in a different order — the registration order, its reverse, then both
  started further round the list — because what a fixed order would still carry from
  one row to the next is the machine itself: the row after a two-minute sweep starts
  on a hotter package than the row after a five-second one. The order is a balance,
  not a randomization, and what is left of the effect is published: each row carries
  `pass_spread` (its slowest pass mean over its fastest), and the report carries
  `process_noise`, the same comparison over every pass pair of every row — a
  process-level A/A, and the bound to read a small ratio against.

  **The warmup starts from a settled heap.** Before it warms, a row's process forces a
  major GC, so the warmup begins from the heap its engine and file set occupy rather
  than from the garbage loading them left (`settle_heap` in `bench_row.ts`; recorded
  per row as `settled_heap_bytes`). This is deliberately NOT the same knob as the
  per-iteration hook below: it normalizes where a row *starts* without touching the
  measured workload's own GC profile, which is why it is always on where that one is
  off. It needs `--expose-gc` (every timed `bench:*:run` task passes it, and a row's
  process is started with the same flags); without the flag it silently no-ops, so
  the run prints a ⚠ before the timed phase rather than publishing numbers with the
  control quietly gone.

  **One impl gets more than a GC.** biome's wasm linear memory leaks per call
  (`Workspace.openFile` retains ~4.5 B per source byte and `closeFile` frees
  nothing) and never shrinks, so a GC settles nothing and a TypeScript row on Node
  tripled its sweep time once the process passed ~1 GB — a size one pass of that row
  reaches in its own process, so isolation does not retire this. `lib/biome.ts`
  therefore re-instantiates the wasm module once the sweeps it has run have grown its
  linear memory by more than 16 MiB (`RESET_GROWTH_BYTES`), checked before the warmup
  and between every two sweeps (~10 ms a swap, outside every timer) — so the svelte
  and TypeScript rows start every sweep on a fresh instance, the css row every ~4
  sweeps, and a millisecond-sweep `BENCH_LIMIT` row almost never (there, a 70 MB
  instantiation per sweep out-churns the collector). Keyed on growth, not on a size,
  because the cost of a grown heap is runtime-dependent: on V8 the sweep time is flat
  to at least 974 MB, while on JSC it climbed with the buffer's size when the row
  shared a process with prettier-class rows (`benches/js/diagnostics/biome_heap_probe.ts`,
  whose `--prelude` reproduces that shared process). A fresh instance's slower first
  sweep costs a few percent, paid on every sweep of every runtime alike — the GC's
  footing (a settled heap per sweep) for the one heap a GC cannot settle; the leak
  itself is disclosed rather than measured.

  **What isolation costs.** Wall time: every pass of every row pays its own start-up,
  engine load and warmup, and a slow row is floor-bound in each pass. And it measures
  an engine alone in a process, which is not how every consumer runs it — a formatter
  called from an editor host or a build shares its process with whatever else is
  loaded. That is the right trade for a comparison: a number that depends on the
  row's process-mates is a fact about the roster, not about the tool.
- **Measurement stability is disclosed, not assumed.** Every published `Nx` divides
  two means, so it inherits both means' noise. A per-runtime report carries a **§Unstable Rows**
  section for any row whose cv (`std_dev / mean`, post-outlier-removal) reaches 10%,
  and the cross-runtime report names the **within-noise** deltas whose difference is
  smaller than the combined noise of the two rows they divide. Both are reading aids,
  not significance tests — the Welch test lives in `benchmark_baseline_compare` and
  needs `--compare-baseline`, which a plain `npm run bench` never runs.
  Calibration: across the reports the threshold was set against, cv ran median 1.0% /
  p90 3.1%, so 10% is ~3× the p90 rather than a round number (the live rows are each
  committed report's §Unstable Rows; a value restated here only goes stale). Those
  reports timed every row once, in one shared process; a row's cv now pools several
  fresh processes and so includes the variation between them, which is the larger and
  the more honest figure — re-derive the calibration from a refreshed report's
  `entries[].cv` and `process_noise` before moving the threshold.

  The cleaned cv is not the whole test: a row is also unstable on its RAW cv (a second
  mode the MAD cleaner deleted), on a `drift` past 5% (within one pass, the second half
  of its timings against the first), or on a `pass_spread` past 5% (its passes — fresh
  processes of the same row — sat at different levels, which every in-process reading
  reports as quiet). One refresh's `format/typescript/biome-wasm` under Node
  ran four ~4.9 s sweeps and three ~12.5 s ones as biome's wasm heap leaked past
  ~1 GB, and the cleaner's keep-closest fallback published a mean that was neither
  mode; at most other sample counts the same row would have cleaned to a cv under 6%
  with no flag at all — hence the raw readings, and why a longer window is not the fix
  (it moves a drifting row's answer rather than converging it). The drift's sign is
  the mechanism — negative, the row got faster while measured (under-warmed);
  positive, slower (degrading) — which is also why warmup is floored by time
  (`BENCH_WARMUP_MS`): a fixed three sweeps left every fast row still tiering inside
  its window, a negative drift on all three runtimes.

  Every pair of runtimes is classified, and the cells that land inside their noise
  are the combined report's **Within noise** line (a handful per refresh, each at
  ~1.00x — confirming "no difference" rather than overturning a reading). A row timed
  in several passes is read there on its PASS MEANS: its published mean is their
  mean, so their spread is the error it carries, where its pooled cv is one sweep's
  spread — larger, and it would call real runtime differences noise. Three passes a
  side are needed before a cell is called quiet. A one-pass sibling (`BENCH_PASSES=1`,
  or a report from before passes) has only its sweeps, and is read on its cleaned cv
  behind ten cleaned timings a side: sample count varies by two orders of magnitude
  across one table (a multi-second row gets its sweep floor of 8), and a cv from a
  handful of timings that happen to agree is not evidence of quiet. Each cell prints
  the `n` it was read from, in its own unit.
- **Per-iteration forced GC** — off by default (`BENCH_GC=1` makes the bench call
  `globalThis.gc()` between every iteration), and not a uniform bias. Measured on a
  BENCH_LIMIT=20 / 500ms / WARMUP=2 sample: low-allocation paths are penalized heavily (`tsv-internal` 1.4–1.7× slower with the
  hook on, `svelte/compiler` 2.8× — it allocates JS objects every call); format
  paths land 1.07–1.24× slower; CSS workloads on large inputs *reverse* the trend
  (up to 1.6× **faster**, since amortizing GC per-iteration avoids long mid-loop
  major-GC stalls). Default off because published ratios should reflect what
  users see in real code (opportunistic GC); enable it for the stability of
  forced GC on a noisy high-allocation workload. A report generated with the hook
  on has a narrower internal-vs-default-parse spread, so don't diff numbers across the two
  configurations line-for-line.
- **tsv's default parse rows and `oxc-parser` match in kind of payload and in tier
  (the whole tree, eagerly), not in transfer; `oxc-parser`'s default path is not lazy.** In oxc-parser's _default_ mode (what we call), the AST
  is serialized to a JSON string in Rust and deserialized in JS — the native package's
  `index.js` `wrap()` runs `JSON.parse` on `.program` access (verified: `typeof program
  === 'object'`). tsv's rows take the packages' tape route instead: Rust writes the
  span-only wire's binary tape straight from the AST, and hands the tape over as
  words (copied into a JS-owned buffer by N-API and the FFI wrapper, a view of linear
  memory for `tsv-wasm`), which the generated decoder builds the tree from
  ([tape_format.md](tape_format.md)) — the tree `JSON.parse` would make of the wire, key
  order included, but for acorn's in-memory regex and BigInt literal values.
  And both deliverables are span-only — tsv's wire, the one every binding ships, carries
  `start`/`end` and no per-node `loc`, as oxc's default AST does (oxc pads
  `decorators`/`optional`/`typeAnnotation` where tsv omits them, so its tree is the
  larger). The
  per-node `loc` the acorn / Svelte drop-in shape carries is a view tsv computes on
  request (`{locations: true}`, built in JS as the tape is decoded) rather than a wire
  it ships — measured on the loc-bearing Rust emitter: 46–48% of TS wire bytes and ~61%
  of its `JSON.parse` time, three nested objects per node — and the `+locations` rows
  below price it. Further non-obvious points:
  - **The WASI binding (`oxc-parser-wasm`) does _not_ wrap**, so `.program` is
    the raw unparsed JSON _string_ — `lib/oxc_wasm.ts` runs it through the native
    package's own deserializer (`src-js/wrap.js` `jsonParseAst`) so the row
    materializes the same AST; without that the row would skip the parse and
    look artificially fast, even beating native oxc.
  - **Regex literals cost every row a `RegExp` compile.** `oxc-parser` and `yuku` both
    set a regex `Literal`'s `value` to a real `RegExp`, and so does tsv's decoder, as acorn
    does (and a BigInt literal's to a `bigint` — [tape_format.md §The JS values JSON cannot
    hold](tape_format.md#the-js-values-json-cannot-hold)), so the rows do the same work per
    literal.
  - **There is intentionally no `oxc-parser-lazy` row.** oxc's lazy mode (`experimentalLazy`
    raw transfer, native-only — `rawTransferSupported()` is `false` on WASI) returns getters
    over the transfer buffer and builds a node's object when it is read. A caller that calls
    the result's `dispose()` gets the buffer back for the next parse, and the call is then far
    cheaper than either eager path; one that doesn't waits on the garbage collector and pays
    for a fresh buffer each time. Either way it hands over no tree, so it belongs beside no
    materializing row, and what it costs in use depends on how many nodes a visitor reads.
    Nor is it a counterpart to `tsv-internal` / `tsv-wasm-internal`, which parse and hand
    JS nothing: it parses into the shared buffer and prepares it for JS to read.
  - **`oxc-parser-raw` times oxc's eager raw transfer, the faster of its two full-tree
    transfers.** `rawTransfer` (native-only; the deprecated `experimentalRawTransfer`
    spelling still lands, with a warning) has the Rust side write the AST into a shared
    buffer that a generated JS
    deserializer builds the objects from, skipping the JSON string. It is a different
    TRANSFER, not a different product: deserialization is eager and complete before
    `parseSync` returns (the buffer is reused by the next parse, so nothing can stay
    lazy), the tree is byte-identical to the default path's (`BigInt` / `RegExp`
    literal values included), and the pre-flight grades that byte parity per file on
    every run — a FATAL check, like tsv's own binding pairs, since the row shares
    `oxc-parser`'s payload tier and comparison notes on exactly that claim
    (`sibling_outputs_must_match`). Init also proves the option landed (the result's
    `program` must not be the default path's `jsonParseAst` getter, with a vacuity
    guard on the default side), so a renamed key cannot time JSON under the raw name.
    A probe at oxc-parser 0.150.0 measured it ~2.8x faster than the JSON path with
    `.program` materialized (fuz_util's `src/lib` `.ts`: 10.8 vs 30.7 ms per sweep) —
    enough to reverse a native `parse/typescript` ratio against a `tsv` that crossed as
    JSON, which is why the row is published rather than footnoted. tsv's rows cross by
    the same kind of transfer — a binary buffer and a generated decoder — so
    `tsv` vs `oxc-parser-raw` is the pair closest in mechanism: each writes its buffer
    straight from the AST.
    Absent wherever `rawTransferSupported()` is false (its own impl slot, so the
    absence is recorded in `unavailable` rather than read as a missing row).
- **The `+locations` rows price `{locations: true}`, and they are not opponents of
  tsv's own rows.** `tsv+locations` and its wasm sibling call the published
  `parse_<lang>(source, {locations: true})`: the default row's parse, its tape decoded in
  the decoder's loc mode (`crates/tsv_wasm/npm/tape_decode.js`, building each `loc` as it
  builds the record, over the rules `locations_core.js` states), the line-table build inside
  the timed region. The facade names the export's language to the decoder (the line rule and
  the Svelte stamping both key on it), every language has the pair, and they are perf-only: their
  parse is the default row's, so a coverage table would learn nothing from them. Read them
  against `tsv` / `tsv-wasm`: the report's
  `{locations: true}` cost note computes that ratio from the run's own rows. The
  located tree is the tree `tsv parse --locations` writes, in every language and key
  order: tsv's Rust writer and the decoder's loc mode implement one `loc` definition, held
  equal over the fixture tree by `npm run check:tape` (and the reconstruction by
  `npm run check:loc`). On TypeScript that is acorn's AST exactly,
  so `+locations` against the canonical parser is the payload-matched canonical read
  (a curated line under the TypeScript and Svelte parse groups); on Svelte it is a
  superset of Svelte's own `loc` (every positioned object carries one, where Svelte's wire
  gives `loc` only to acorn-parsed nodes), as that line's note says. CSS gets no such line:
  `parseCss` emits no `loc`, so there the default row's own bar is the payload-matched read.
- **The canonical parse baselines carry `loc`; tsv's default rows do not.** The
  `acorn-typescript` row runs acorn with `locations: true` (Svelte's configuration of
  it — `lib/canonical.ts`), and `svelte/compiler` emits Svelte's own sparse `loc`, so
  the parse groups' bars compare a span-only tree against a loc-bearing one on
  TypeScript and Svelte. The report says so beside every canonical parse cell, and the
  `+locations` vs canonical line is the read with `loc` on both sides.
- **The `yuku` rows need two corrections to be honest, and both are
  load-bearing.** yuku is payload-matched to oxc (span-only AST, same padding
  fields), so read it against `oxc-parser` / `tsv`. **Both halves of
  that are measured, not inferred**: on a real TS file the forced tree is plain
  objects with **zero accessor properties** anywhere — so nothing stays lazy behind
  `.program`, and a deep walk afterwards adds no measurable time (a lazily-decoded
  tree would pay exactly there) — and `JSON.stringify` of it matches oxc's length
  exactly. Its JS API carries two traps `lib/yuku.ts`
  `parse_yuku` defuses, reached by BOTH rows since one `YukuImplementation` drives
  both cores:
  - **`parse()` is LAZY.** It runs the Zig parse and returns a `SourceFile` whose
    memoized getters decode the binary buffer it produced; the JS AST decodes only
    when `.program` is read. Forcing it
    is a large share of the row's time in the harness path, on both cores — an
    unforced row would publish that much more throughput for a tree nobody built, and
    wouldn't be measuring the deliverable `oxc-parser` and `tsv` produce. The
    wrapper returns `result.program`; never "simplify" that to `return result`.
  - **The parser is ERROR-TOLERANT — it never throws.** An invalid file yields an
    empty AST plus `diagnostics`, so without reading them every file counts as
    accepted and the coverage row reads 100% regardless of what it parsed — the
    same fabricated-coverage failure the oxc WASI binding's consume-once `errors`
    getter produced. Caught here by construction and by `check_variant_parity`,
    which pairs `yuku` with `yuku-wasm`. Only `severity: 'error'`
    rejects — treating a warning/hint as a failure would under-report coverage.

  Its options are pinned rather than defaulted, on the same rule the formatter
  rows follow: `sourceType: 'module'` (the goal tsv and acorn parse the perf
  corpus at — overridden per file when the harness threads a test262 goal), `lang:
  'ts'` (the corpus collapses `.js`/`.ts`, as tsv and the synthetic `file.ts`
  handed to oxc both do), `semanticErrors: false` (oxc's default; enabling it buys
  a second AST pass no opponent pays for), `attachComments: false` (payload match
  — neither oxc's `.program` nor tsv's wire AST carries comments), and
  `preserveParens: true`. That last is yuku's *and* oxc's default while acorn — and
  so tsv — effectively parses with it off; measured on this corpus it is
  immaterial (a handful of extra nodes per file, inside the noise floor), so it is
  pinned to oxc's value to keep the two span-only rows like-for-like rather than
  re-baselining oxc's committed numbers over a rounding error. Because the module
  is consumed through a cast, `init()` **asserts the pins actually land** — a
  behavioral probe in the spirit of the `dprint` config-diagnostics check, since
  yuku reports nothing for an unrecognized option key. Only the two whose loss
  would be silent are probed (`lang`, `sourceType`); the other three match yuku's
  defaults, so a rename there is a no-op by construction. The two `sourceType`
  probes prove different things: `var await` must be REJECTED under the pinned
  options (pinning the default the perf path relies on, since `module` is also
  what a dropped key falls back to) and ACCEPTED under an explicit `sourceType:
  'script'` — only the second can catch an upstream rename.

  **One disclosed parser difference the goal probe turned up:** yuku's `script`
  goal is *permissive* about part of module syntax — `import` and `export`
  declarations are rejected at `sourceType: 'script'`, but `import.meta` parses
  cleanly there, where tsv and acorn make it a syntax error. The goal lands correctly on the axis the harness threads it for (`await`
  is an ordinary identifier at `script`, reserved at `module`), and a script-goal
  positive carries no module syntax by definition — so this moves no published
  number. It does mean a yuku script-goal *accept* is a weaker claim than a tsv
  one, which would matter if the conformance surface ever graded negatives.

  **There is deliberately no `yuku-internal` row.** yuku's unforced `parse()` *is*
  a genuinely cheaper non-materializing mode, as oxc's `experimentalLazy` is, but it is not `tsv-internal`'s tier either: it has
  already serialized the AST into a binary buffer (and, in wasm, copied it out of
  linear memory) by the time it returns, where `tsv-internal` does no
  serialization at all. Publishing it beside `tsv-internal` would invite exactly
  the tier confusion the `-internal` rows exist to avoid.
- **The split between a call's native side and its object building is a separate tool, not
  rows.** `npm run transfer:split` ([tasks.md](tasks.md)) times, for `tsv`,
  `yuku` and `oxc-parser-raw` under Node, the row's own call beside the nearest call the
  package offers that hands over its buffer and builds nothing: tsv's raw tape export, yuku's
  unforced `parse()`, oxc's lazy mode with no node read. Those three are the non-materializing
  modes the notes above keep out of the table, for the reasons given there, and they are not
  one tier with each other either: tsv's and yuku's have written a buffer and oxc's has none
  to write. Side by side they show where each design spends a call, which no row does. It
  prints a table and publishes nothing; parse and write can't be separated for yuku or oxc
  from their packages, so it splits no further.
- **Some rows are measured but not timed.** The coverage-only rows
  (`rsvelte-fmt`, `markup-fmt-wasm`) are accept rates with no timing, excluded
  from the timed loop, the group intersection, and the perf coverage invariant, so
  they move no other number — see [Coverage-only rows](#coverage-only-rows).

## Implementations

Versions are read automatically from `benches/js/package.json` `dependencies` (and
`force_installed`) at runtime (`lib/versions.ts`).

### Canonical (JS baseline)

`svelte` (parser, `svelte/compiler`) · `acorn` (JS parser base) ·
`@sveltejs/acorn-typescript` (TS extension for acorn) · `prettier` ·
`prettier-plugin-svelte`.

`canonical.ts` formats with a `filepath` hint (`file.ts` / `file.js` /
`file.svelte` / `file.css`) so prettier applies the same extension-specific
heuristics a real on-disk file gets — matching how `tsv_debug`'s sidecar invokes
prettier. Load-bearing on two axes:

- **`.ts` vs `.tsx`.** Without a filepath prettier can't tell them apart and
  force-adds the JSX-disambiguating trailing comma to single-type-param arrows
  (`<T,>`) that a real `.ts` run never emits — which would manufacture phantom
  corpus divergences against code tsv formats correctly.
- **`.js` vs `.ts` parser.** The corpus collapses `.js` and `.ts` into one
  `typescript` Language, but real prettier-on-`.js` (and `.mjs` / `.cjs`) uses the **babel**
  parser (preserves JSDoc `@type` casts) where prettier-on-`.ts` uses **typescript** (strips
  them). `format_async` takes the real source path and routes a JS file through `babel` as
  `file.js`, so the oracle matches a real on-disk `.js` or `.mjs` run (prettier reads a real
  `.cjs` as CommonJS only, where `file.js` tries a module first) — otherwise every `.js` file
  carrying a JSDoc cast reads as a phantom `jsdoc_type_cast_parens` divergence against tsv's
  (correct) uniform preservation. `corpus_compare_format.ts` passes `file.path` for this; the
  benchmark/smoke callers omit it and fall back to the synthetic `file.<ext>`.

### Alternative implementations

- **tsc (`typescript`)** — the TypeScript compiler's own parser; TypeScript, JS,
  parse-only, **conformance surface only**. Not a peer implementation but the
  DEFINITION the other TS rows are measured against, which is why it earns a row on
  the verdict surface and none on the throughput one. Two properties shape how it is
  driven (`lib/tsc.ts`): its parser is **error-recovering** — `createSourceFile`
  never throws, so an accept is defined as `parseDiagnostics.length === 0`, and a
  row scoring "didn't throw" would report a fabricated 100% — and it **infers** the
  parse goal from the file rather than accepting one, so the conformance corpus's
  declared `goal` is ignored for this row alone. 6.x is the last JS implementation;
  7.x is the Go port, published as `typescript` from 7.0, whose npm package ships a
  binary and, so far, only an `unstable/*` JS API — the row moves to it once that is
  stable.
- **oxc-parser (NAPI)** — fast TypeScript parser; TypeScript, JS. Like tsc and yuku
  it does not throw its verdict, it reports it: `parseSync` returns an `errors`
  array whose entries carry a severity (`Error` | `Warning` | `Advice`), so an
  accept is defined as "no FATAL entry" (`oxc_fatal_errors` in `lib/oxc.ts`, shared
  by both bindings). Counting the array's length instead would score a merely
  warned-about file as a rejection — under-reporting oxc's coverage and, in the
  default intersection mode, dropping that file out of the set every row in the
  group is timed on. Measured across the conformance corpus, every diagnostic oxc
  produced was `Error`, so this moves no published number today; it is stated
  because the accept definition should be correct rather than accidentally correct. The classification is written as a NON-fatal denylist rather than an
  `Error` allowlist, so an upstream rename of that value degrades to the
  conservative reading instead of fabricating a 100% row, and `init` additionally
  proves a real syntax error still lands as fatal. Every call passes a `sourceType`
  (`module` when the file declares none): left unset, oxc infers the goal and reads an
  import-free `file.ts` as a script.
- **oxc-parser raw transfer (`oxc-parser-raw`, NAPI)** — the same native parse over
  `rawTransfer`, the same tree, eagerly deserialized from a shared buffer
  instead of a JSON string (see §Fairness caveats); native only (`lib/oxc_raw.ts`).
- **oxc-parser with its semantic pass (`oxc-parser+semantic`, NAPI)** — conformance-only: the
  same native parse with `showSemanticErrors` on, so the early errors oxc leaves to that pass
  count as rejections.
- **oxfmt (NAPI)** — fast formatter; TypeScript, JS, CSS, Svelte (experimental).
  The native Rust formatter handles **JS/TS *and* CSS**; only **Svelte**
  routes through a JS-side fallback into oxfmt's **bundled prettier**
  (`dist/apis-*.js` `formatFile` → `prettier.format`) plus a bundled svelte plugin,
  with `prettier-plugin-oxfmt` formatting the embedded `<script>` through the
  native `jsTextToDoc`. So `tsv` vs `oxfmt` is a native-vs-native engine race on
  **TypeScript AND CSS**; only the **svelte** oxfmt row is (mostly) a
  prettier-pipeline number in oxfmt packaging — read that one ratio accordingly.
  The report corroborates: oxfmt ≈ prettier on svelte (~1x), but an order of
  magnitude faster on css and TS. Its pinned options are hoisted out of the per-call path and
  proven to land at `init` — once per language it formats, so the Svelte fallback's
  own layout is proven too (see the pinning bullet in
  [Fairness caveats](#fairness-caveats)).
- **biome (WASM)** — formatter/linter; TypeScript, JS, CSS, and Svelte (inside its
  HTML formatter, which parses Svelte's own syntax and reprints the markup, the
  template's expressions and the embedded `<script>`/`<style>`, as
  prettier-plugin-svelte and tsv do; still experimental, turned on by
  `html.experimentalFullSupportEnabled`).
  Its per-language `formatter` sections inherit the top-level one and override it
  where they set a key (measured in both directions); each repeats the shared
  values anyway, so a rename reaching only the top-level block can't un-pin every
  language at once. The pins are proven to land at `init`, **per language**, the
  svelte probe also guarding `experimentalFullSupportEnabled` — see the pinning
  bullet in [Fairness caveats](#fairness-caveats). Like oxc it does not throw its verdict:
  `formatContent` formats only a file with no syntax diagnostics and otherwise hands
  the **input back unformatted**, so an accept is defined as "no FATAL diagnostic"
  (`biome_fatal_diagnostics` in `lib/biome.ts`, a non-fatal denylist for the same
  conservative-degradation reason as oxc's, with an `init` probe proving a genuine
  syntax error still reports as fatal). Reading the returned string alone would
  count a no-op as a formatted file — a free file in biome's timed sweep and a
  fabricated 100% in its coverage. The real-corpus files it rejects are catalogued
  in `lib/perf_omit.ts`; each one leaves the whole group's timed set, not just
  biome's (see the intersection bullet in [Fairness caveats](#fairness-caveats)).
- **dprint (WASM)** — formatter; **TypeScript, JS only**. This is the engine
  **`deno fmt` runs** for TS/JS (`dprint-plugin-typescript`), loaded in-process as
  its Wasm plugin. Deliberately NOT a `deno fmt` subprocess row: that would exist
  only under Deno (against the three-runtime design) and would time process spawn +
  IPC rather than format work, cold on every call against warm opponents. The row
  is named for what it measures — the engine — not the CLI, whose wrapping (config
  discovery, file IO, its own CSS/HTML/markdown plugins) is out of scope.
  `@dprint/typescript` matches `ts,tsx,js,jsx,mjs,cjs,mts,cts` and **rejects CSS and
  Svelte outright** (verified), so unlike oxfmt/biome it contributes no css or
  svelte row; dprint's CSS plugin is a separate Wasm plugin with its own row
  (**malva**, below), and so is its Svelte plugin (**markup_fmt**, below — a
  coverage-only row). Config is asserted to LAND: dprint reports an unrecognized
  key as a diagnostic rather than throwing, so `lib/dprint.ts` fails init if
  `getConfigDiagnostics()` is non-empty — else a renamed key would silently leave an
  option at its default and skew the row — and, since a recognized key is not a
  landed value, it also runs the shared behavioral probe.
- **yuku (NAPI) / yuku on @yuku-toolchain/wasm (WASM)** — the `yuku` and
  `yuku-wasm` rows: a JS/TS parser written in Zig; **TypeScript, JS only** — no
  Svelte, no CSS, no
  formatter row, so it contributes two rows to `parse/typescript` on both surfaces, plus the
  conformance-only `yuku+semantic` (its opt-in semantic pass, `semanticErrors`), and nothing else.
  One JS package over two cores: `yuku` holds `parse` and the tree decoder, and its
  default core loads the native addon (`@yuku-toolchain/<os>-<arch>`), falling back
  to a wasm copy it inlines when none loads; the wasm row hands the same `parse` a
  `Core` built from `@yuku-toolchain/wasm`'s `yuku.wasm`, with no addons. Its default AST is span-only and padded exactly like oxc's (`decorators: []` /
  `typeAnnotation: null` / `optional: false`, no per-node `loc`). That payload match,
  and the two JS-API traps `lib/yuku.ts` must defuse — `parse()` is **lazy**, the
  parser is **error-tolerant** — are in [Fairness caveats](#fairness-caveats). **One
  `YukuImplementation` drives both cores** (constructed twice, the row name
  selecting the core): the module, options and decoder are one object either way,
  so a wrapper per core would be a copy free to drift, which is exactly how the oxc
  WASI row broke. That's the difference from `oxc.ts`/`oxc_wasm.ts`, whose two
  packages genuinely differ. A third trap is which engine a row runs: the default
  core's wasm fallback is silent, and so is an unknown `core` key, so the wrapper
  asserts at init that the native row's core loaded the addon and that a parse
  handed the wasm row's core loaded the wasm module; otherwise either row could time
  the other engine under its label. Both cores are yuku's whole engine and carry its
  analyzer and printer too, so their binary-size rows are not parse-only builds. Unlike oxc's wasi binding the wasm package
  declares no `cpu`/`os`, so it installs as an ordinary dep everywhere and needs no
  force-fetch. Both rows run on both surfaces.
- **rsvelte-fmt (native binary)** — the other Rust-native Svelte formatter;
  **Svelte only**, and **coverage-only**. See below.
- **rsvelte parse (N-API)** — rsvelte's Svelte **parser**, and the **only
  third-party engine on the `parse/svelte` surface**: the rest of that group is
  `svelte/compiler` (the oracle) and tsv's own variants, so without it tsv is
  measured against its own reference and nothing else. Two rows. `rsvelte-parse` matches
  tsv's default parse rows in **tier** (each hands JS the whole tree, eagerly: rsvelte as a
  compact JSON string the caller `JSON.parse`s, tsv as the binary tape its generated
  decoder reads) but not in **payload**: it emits Svelte's own wire — `loc` on the acorn-parsed nodes plus
  `name_loc` — where `tsv` carries no `loc` at all and its
  `+locations` sibling a `loc` on every positioned object. Neither tsv row is
  payload-matched to it, so it gets no curated comparison line; the report's fairness
  note beside its cell states which side carries the extra `loc`.
  Because rsvelte claims the same drop-in contract tsv does, the row is a
  conformance datum too: on a real component its AST differs from
  `svelte/compiler` **only in the embedded TypeScript layer**, and there on a
  handful of node kinds (a `TSNamedTupleMember`/`TSTupleType` pair vanishing, a
  `TSUnknownKeyword` appearing where the oracle has a concrete type), where tsv is
  byte-exact by `corpus:compare:parse`'s deep diff. It parses the whole
  conformance Svelte corpus without a host fault — worth stating because a native
  addon that faults the host kills the whole run (../benches/js/CLAUDE.md §Known
  Issues).
  ⚠ `rsvelte-parse-skip-expr-loc` is named for the **option it passes**, not for
  tsv's span-only wire, because the reductions differ: tsv's wire carries no per-node
  `loc` at all, `skipExpressionLoc` drops `loc` from every JS node but keeps
  `name_loc` on elements, attributes, and directives. Read the pair as "each
  tool's own lighter wire", never as one payload measured twice — which is why it
  is absent from the payload-matched lines. Package choice is deliberate and
  documented in `lib/rsvelte_parse.ts`: `@rsvelte/compiler` also exists but is a
  WASM bundle whose `parse_svelte` takes no options and **pretty-prints** its JSON
  (formatted inside the wasm, so not opt-out-able), which would rank JSON
  indentation rather than parse work.
- **swc (`@swc/core`, N-API)** — the most widely deployed Rust TS/JS parser, the
  engine `parse/typescript` otherwise lacks beside two bindings each of oxc and
  yuku. Parse-only (swc ships no formatter), on **both surfaces**. Its AST
  is its own dialect — root `Module`, positions on a `span` rather than `loc`, node
  kinds `Ts`-prefixed — so it carries the oxc-class payload disclosure and is *not*
  an opponent for the span-only curated lines (it is not span-only-padded either).
  Two properties shape `lib/swc.ts`: **config must land** — swc defaults
  `decorators: false` and accepts unknown option keys silently, so a decorated
  class fails with a bare "Expression expected" that reads as a parser limit (this
  alone produced one phantom corpus rejection), and `init()` parses a decorator to
  prove the option took effect; and it **throws** on invalid input, so an accept is
  an accept — no correction needed like yuku's error-tolerance or tsc's
  `parseDiagnostics`. Its goal axis is spelled `isModule`, **not** `script` (that
  key is inert — verified in both directions), which is what lets it score
  script-goal test262 files rather than counting them as module-goal failures. It
  survives the whole conformance corpus with no host fault — which matters because
  swc has no WASM row to fall back on. Its one
  real-corpus rejection, catalogued in `lib/perf_omit.ts`, is the parser's own
  limit: it enforces the strict-mode `eval`/`arguments` binding early error tsv
  defers, with `dts: true` passed explicitly as well.
- **malva (WASM)** — dprint's CSS formatter, loaded over the same
  `@dprint/formatter` host as `@dprint/typescript`, so it adds a wasm-tier engine
  to `format/css` for one more plugin wasm and no new machinery. **CSS only,
  enforced by the plugin** — it rejects `.svelte` and `.ts` with "unknown file
  extension", mirroring `@dprint/typescript`'s rejection of CSS and Svelte, so
  the language list is not a policy the wrapper could get wrong. It and
  `biome-wasm` are the group's two wasm-tier engines.
- **markup_fmt (WASM)** — dprint's Svelte formatter (`dprint-plugin-markup`, by
  malva's author), **Svelte only**, and **coverage-only**. The plugin formats the
  markup and hands every embedded `<script>`, `<style>` and template expression
  back to the host, so `lib/markup.ts` composes it with `@dprint/typescript` and
  malva in one `createContext` — how the dprint CLI composes plugins — and the
  embedded code goes through exactly the `dprint-wasm` and `malva-wasm` rows'
  configs. Without them the row would leave script, style and expressions as
  written. A syntax error anywhere, embedded regions included, throws, so an accept
  is a whole-component format — and init probes each embed hop (script, template
  expression, style), since a region whose plugin went missing would come back as
  written rather than throw. Why it is not timed: see [Coverage-only
  rows](#coverage-only-rows). It also formats HTML, Vue, Astro and template
  dialects, which tsv does not, so it contributes no other row.
- **postcss (JS)** — the first third-party engine on `parse/css`, earned on one
  argument: it is the parser behind prettier's CSS printer, i.e. behind the
  `format/css` **baseline**, which the parse surface therefore could not see. Not
  payload-matched (a CSSOM-ish `Root` with `nodes`/`raws`, not the `parseCss` shape
  tsv is a drop-in for). **No native peer can be added to that group**: none of the
  Rust CSS tools considered exposes a parse call to JS — lightningcss ships
  `transform`/`bundle` only (its `./ast` export is types for the `visitor` callback,
  which can hand JS the whole `StyleSheet` but only as a side channel of a
  transform run, not a parse product), biome's `js-api` exposes
  `formatContent`/`lintContent`/`openProject`, malva is a formatter, oxc's CSS
  is `oxc_formatter_css` with no JS parse binding, and swc's CSS package
  (`@swc/css`) exposes `minify`/`transform` only. So that surface's missing native
  row is an **availability fact, not an omission**. `css-tree` was evaluated for
  this slot and rejected: it parses an unclosed block without error even with
  `onParseError` supplied, so its accept rate would read ~100% vacuously, where
  postcss throws (as it does on unclosed strings and comments, unterminated
  brackets, and a declaration missing its colon).

  ⚠ **Read a `parse/css` coverage delta as grammar coverage, not conformance.**
  Unlike `svelte/compiler` on the Svelte surface, `parseCss` is **not a validity
  oracle in either direction**, so the reference row is not a ceiling. Measured
  over the conformance CSS corpus, postcss lands marginally *above* it — and the
  gap is two-sided: postcss **rejects** a handful of files `parseCss` accepts
  (genuinely invalid CSS — `//` comments, a missing semicolon), and **accepts**
  more that `parseCss` rejects, much of it valid modern CSS Svelte's parser
  simply doesn't implement (`css-mixins` rules and dashed functions, a quoted
  `:lang("…")`, a `{ … }` custom-property value) rather than anything malformed.
  A smaller share is preprocessor syntax living in prettier's `.css` fixtures
  (SCSS `@extend`, `@apply`, the `postcss-plugins/` cases), which postcss parses
  structurally because it does not validate at-rule preludes at all. tsv is a
  drop-in for `parseCss` and tracks it by design, so a postcss row above tsv is neither a tsv gap nor postcss laxity —
  it is two different grammars, and the per-source coverage table is what keeps
  them legible. `npm run css:over-acceptance` is the axis itself — every
  `parse/css` tool scored over the files `parseCss` rejects, with the reject count
  pinned so the reference row's grammar can't move unnoticed.

### Coverage-only rows

A coverage-only row (`BenchmarkTask.coverage_only`) is an impl the pre-flight runs
over the whole corpus — so its accept rate is measured and published — but that the
timed loop never touches. Each is untimed for its own reason, published beside its
accept rate (`report.ts` `COVERAGE_ONLY_REASONS`).

#### rsvelte-fmt: no in-process API

**Why it can't be timed.** It ships no in-process format API in any package: the
npm package is a Node launcher that `spawnSync`s a prebuilt binary, the sibling
`@rsvelte/vite-plugin-svelte-native` N-API addon is the *compiler* (`compile` /
`parse` / `svelte2tsx`, no format export), and `@rsvelte/compiler` is a wasm
compile/lint bundle with no format export either. The one other in-process path is
`@rsvelte/language-server`, whose native server formats over LSP
`textDocument/formatting` — a JSON-RPC round trip per file, a config it resolves
from the project rather than one passed in, and a release line of its own, so not
the engine the coverage row measures. Driving the CLI means a process per file.
Measured on a ~5 KB `.svelte` file the binary costs ~2.4 ms of which ~1.3 ms is the
bare spawn floor (`--version`), against tsv's ~0.09 ms in-process — a timed row
would rank `fork`/`exec` and report it as an engine gap. Same objection that keeps
`deno fmt` out as a subprocess row, with one difference: dprint had an in-process
engine to measure instead, and rsvelte-fmt has none, so the choice was a disclosed
non-number or no row.

**The shape that DOES suit a CLI already exists.** The separate hyperfine
comparison (`../oxc-bench-formatter`, published on tsv.fuz.dev) benches
rsvelte-fmt end-to-end — process spawn, discovery, IO, each tool's own
parallelism, plus peak memory — on a third-party `.svelte` corpus. That's where its
speed numbers live; this row answers only "what does it accept."

Bun's formatter (`bun fmt`) is the same shape — a subcommand of the Bun executable
with no in-process format entry — so it has no timed row for the same reason. No
coverage-only row has been added for it either (one would drive its CLI per file, as
rsvelte-fmt's does). The hyperfine comparison times it end-to-end beside tsv in that
comparison's TypeScript, single-file and Svelte scenarios.

**Svelte only.** Its `.ts`/`.js` path is `oxc_formatter` and its CSS path
`oxc_formatter_css` — the same engine as the `oxfmt` row, by its own
`--no-native-js` / `--no-native-css` escape-hatch docs. A ts or css row would
re-measure oxfmt's acceptance through a spawn, adding no information.

**Setup.** The binary comes from `@rsvelte/fmt`'s platform `optionalDependency` and
is exec'd directly, not through the published Node launcher (which would add a Node
cold start measuring npm packaging). `lib/rsvelte.ts` probes `--version` at init, so
a present-but-unexecutable package fails as a broken setup instead of reading as an
honest 0%. Under Deno the spawn needs `--allow-run`; every published platform
path is listed on `bench:deno:run` and `smoke` (see the `//rsvelte-allow-run` note
in `deno.json`).

#### markup_fmt: rejects real Svelte

**Why it isn't timed.** It has an in-process API and would run in the warm loop like
every other wasm row — the obstacle is what it accepts. It rejects valid Svelte the
perf corpus holds, chiefly a quoted `style` attribute whose value is no declaration
list (a map component's `style="https://…/style.json"` prop, which it parses as CSS)
and some inline arrow-function event handlers (`onkeydown={(e) => {…}}`). On the
perf surface every in-scope tool must process every file, and a file any timed row
rejects leaves every row's timed set, so a timed row would need a `PERF_OMITS` entry
per rejected file and would remove those files — whole example and docs pages among
them — from every published Svelte number. Measured for
what it accepts instead (the report's coverage line carries the live rate). Time it
once upstream accepts the corpus: drop `coverage_only` at its registration in
`lib/implementations.ts` and its entry in `COVERAGE_ONLY_REASONS`.

#### What the flag must be honored by

Four places, three in the pre-flight process (`bench_preflight.ts`) and one in the
report (`bench.ts`), each load-bearing:

1. The **timed phase** skips it (pre-flight plans no timed row for it, so no process
   is ever started to time it).
2. The per-group **intersection** skips it — otherwise a file only it rejects would
   drop out of the set every real row is timed on, letting a non-participant move
   the published numbers.
3. The perf **100%-coverage hard-fail** skips it: that invariant governs tools whose
   throughput is published, and sub-100% here is the measurement rather than an
   erosion of one.
4. Its report row is **synthesized** (`build_coverage_entries(true)`) with null
   timing and `files_iterated: null`, since the bench library produced no result for
   it — without that its coverage would vanish for not being a speed.

The markdown renders them as a per-group `**Coverage-only (not timed):**` line
carrying each row's reason inline, so an untimed name in a throughput report is
never unexplained; a coverage-only row with no reason fails the run at pre-flight,
before anything is timed.

### OXC package details

**oxc-parser** ships three package types (the native one drives three rows: `oxc-parser`
over the default JSON transfer, `oxc-parser-raw` over raw transfer, and the conformance-only
`oxc-parser+semantic`, its opt-in semantic pass `showSemanticErrors`):

- **Main** (`oxc-parser`): JS wrapper with platform detection; contains
  `src-js/wasm.js` for direct WASM usage. `NAPI_RS_FORCE_WASI` forces WASM.
- **Native bindings** (`@oxc-parser/binding-{platform}`): one `.node` file per
  platform, listed as `optionalDependencies` of main.
- **WASM binding** (`@oxc-parser/binding-wasm32-wasi`): official WASI build,
  published alongside native at each oxc-parser version (not a separate product) but
  not listed among main's `optionalDependencies` — hence the force-fetch below. Depends on `@napi-rs/wasm-runtime` → `@emnapi/runtime`, `@emnapi/core`,
  `@tybys/wasm-util`. (`@oxc-parser/wasm` exists on npm but is **deprecated**.)
  Its default CJS entry uses `node:wasi`, which Node and Deno instantiate (Deno only
  with write access to `/`, which the entry preopens); Bun's `WASI` has no
  `initialize`, so `lib/oxc_wasm.ts` sends Bun alone to the browser entry
  (`…/parser.wasi-browser.js`, `fetch()` + `WebAssembly` via `@napi-rs/wasm-runtime`).

**oxfmt** ships native bindings only: main (`oxfmt`, a JS wrapper bundling Prettier
internals, depending on `tinypool` for the CLI only) and `@oxfmt/binding-{platform}`.
**No WASM variant exists.** Svelte support is experimental (added in
v0.49); the bench enables it and lets the per-file try/catch + effective-corpus
report quantify coverage.

## Binary size reporting

Benchmark output includes a binary/WASM size comparison. Each row reports **raw
on-disk size** plus **gzipped size** (≈ npm-tarball wire size) of the **whole set a
consumer loads**: the binary plus a minified bundle of the JS entry beside it, built at
collection time like the `js bundle` rows (`JS_BUNDLES`, entries in
`size_bundles/js_*.ts`, binaries left external), with the JS part also shown on its own
(`of which JS`). A bundle counts what its entry can reach, lazily loaded modules included
(oxfmt's reaches a whole prettier). tsv's entries read the staged packages
(`build:bench:packages`), so a stale staging leaves that row's JS absent rather than
sizing JS older than its binary. Rows are grouped by kind
(WASM, native, and the synthesized `js bundle` rows of the canonical toolchain) with
ratios relative to `tsv` — wasm and js-bundle rows against `tsv-wasm`; the native anchor is the
binding the RUNTIME benchmarks (`tsv (ffi)` under Deno, `tsv (napi)` under Node/Bun),
so the same third-party artifact reads a different `vs tsv` in the deno and node/bun
reports; each table's footnote names its anchor. Implementation:
`lib/binary_sizes.ts`; JSON output carries a per-entry `gzip_bytes: number | null` for the
binary and, from report `version` 26, `js_bytes` / `js_gzip_bytes` for the JS beside it
(the whole set is `bytes + js_bytes`).

Sizes are **decimal** (`MB` = 1,000,000 B) — the convention shared by every byte
figure the harness prints (this table, the report's `**Corpus:**` line, the terminal
corpus block) and by the publish scripts' `format_size`, so a publish log and this
table compare without asking which `MB` each meant. The same label over two conventions is a disagreement no output can
resolve; the JSON carries raw byte counts for anyone who wants binary units.

The deliberate holdout is `tsv_debug profile`, whose sizes are binary and whose
headline metric is µs per binary KB — a rate whose divisor defines it, with recorded
baselines in [performance.md](performance.md) that redefining it would silently
invalidate. It never sits beside these numbers.

**A row exists only for an artifact on disk**, so this is the one report section
whose *composition* varies by machine — and the ratios read the same either way
(`biome is Nx tsv`), so an omission is easy to miss. The top-level
`binary_sizes_absent` is the disclosure: every label the collector reached for and
did not find. Three different facts share that list, told apart by the label. A **tsv**
variant (`tsv format (ffi)`, `tsv-parse-wasm`, …) is absent whenever its optional
build task hasn't run, routine on a machine that built only what it measures. A
**third-party** label is absent although its impl initialized, which means the
package shipped nothing where this module looked — a stale path here, or an upstream
layout change. The one third-party label with a benign reading is `oxc-parser
(wasm)`: its binding lives in no manifest, so a plain `npm install` leaves it absent
with nothing else wrong. A `<label> (js)` entry is a third fact: the row is present but
its JS was not sized (a failed bundle, or a tsv row's stale or absent staging), so that
row's size is its binary alone.

- **`tsv`**: native FFI (`.so`/`.dylib`/`.dll`), N-API addon (`.node`), and WASM.
  The FFI side ships three rows from one `tsv_ffi` crate via its `format`/`parse`
  features (matching the three WASM rows): full `libtsv_ffi` (both features — the
  profile-guided build the perf rows load, from `.pgo/bench/`), `tsv format (ffi)`
  (`target/ffi-format/release`, no convert layer — scope-matched to `oxfmt
  (napi)`), and `tsv parse (ffi)` (`target/ffi-parse/release`, printers dropped —
  scope-matched to `oxc-parser (napi)`). The two subsets are PLAIN builds, so against the
  full row they differ by build as well as by scope (profile-guided code is about a fifth
  larger); each size row says which it is (`binary_sizes[].build`). `tsv (napi)` is the
  Node/Bun native path, the profile-guided addon from `.pgo/bench/`, built with the `napi`
  profile (`release` + `panic = "unwind"`, the shipped panic contract), so its size carries
  unwind tables the abort-profile FFI rows don't. The `tsv-wasm` row measures the bench's
  `pkg/all/deno`: the engine `@fuzdev/tsv-wasm` ships plus the `bench` feature's
  `parse_internal_*`, a KB or two over the package's own `.wasm`.
  Native-kind labels name the binding (`ffi`/`napi`), not just "native". `npm run
  bench` builds all of them; subset rows are omitted if those builds haven't run.
- **prettier + the canonical parsers**: three `js bundle` rows, the one family that is
  **synthesized rather than shipped**. The canonical tools publish no single artifact
  — `node_modules/prettier` holds every language plugin in both ESM and CJS, and
  `svelte` a whole compiler and runtime — so installed size answers a different
  question. Each row is instead a minified, tree-shaken bundle of the minimum one
  capability needs, scope-matched to tsv's three builds, from the entries in
  `benches/js/size_bundles/`: the **parsers** (`svelte/compiler`'s `parse` +
  `parseCss`, acorn + `@sveltejs/acorn-typescript` — prettier exposes no public parse
  API, and its internal ASTs are not the product the parse rows compare), the
  **formatter** (`prettier/standalone` + the estree / typescript / babel / postcss
  plugins + `prettier-plugin-svelte`'s browser build, which pulls in Svelte's parser;
  babel stays because the plugin parses template expressions and plain-JS scripts
  through it), and **both**. The full bundle is barely larger than the formatter —
  the formatter already carries the Svelte parser — which is the honest reading, not
  an artifact. `lib/canonical_bundles.ts` builds them with `deno bundle --minify`
  **during the run** (about a second for all three), so a row cannot be stale against
  the installed pins and needs no build task or freshness check; a failed build is an
  absent row. Two things to read them by: minified JS gzips far better than wasm, so
  the raw and gzipped columns rank these rows differently against tsv's; and the
  bundle is the *deployable minimum*, not what a Node consumer loads — a plain
  `import 'prettier'` + `prettier-plugin-svelte` bundles to several times the formatter
  row, since the package entry registers every built-in language. The bundler's
  esbuild moves with the Deno version, so a row can shift by a few bytes across a Deno
  upgrade with no pin moving.
- **biome**: WASM from node_modules.
- **dprint**: WASM (`@dprint/typescript`'s `plugin.wasm`). TS/JS-only scope, so it
  size-compares against the format-only tsv builds.
- **oxc-parser**: N-API binding + WASM (`binding-wasm32-wasi`).
- **oxfmt**: N-API binding (no WASM variant).
- **yuku** (`yuku` / `yuku-wasm` rows): N-API addon + WASM, parse-only in scope (no formatter row) — pair
  each against the parse-only tsv build (`tsv parse (ffi)` / `tsv-parse-wasm`); against
  a bundle carrying the printers it would size a scope difference and read as an
  engine one. As for `oxc-parser` and `dprint`, that pairing is the reader's to
  make: the emitted `vs tsv` ratio anchors every row on the full build. ⚠ Neither
  artifact is a parse-only *build*: both are yuku's whole core, which also carries
  its analyzer and printer, so even that pairing leaves a wider scope on yuku's side.
  Each row's JS (`js_bytes`) is `yuku`'s bundle without its inlined base64 copy of the
  wasm core — the fallback a host with the addon never instantiates, and on the wasm
  row the same core its binary row counts as a file.
- **malva**: WASM (`dprint-plugin-malva`'s `plugin.wasm` — the package ships only
  `*.wasm`, with no JS entry and so no `getPath()` helper like `@dprint/typescript`
  has). CSS-only scope, and tsv has no CSS-only build, so pair it against
  `tsv-format-wasm` knowing malva formats one language where that build formats three.
- **markup_fmt**: WASM (`dprint-plugin-markup`'s `plugin.wasm`, which like malva's
  package ships only the wasm). The row is the markup layer alone: formatting Svelte
  this way also loads the dprint and malva plugins (each its own row), so the three
  together are what that tool needs for a Svelte component.
- **rsvelte-fmt**: the standalone executable from its platform package — the one
  native row not scope-matched to a tsv artifact (it carries a CLI plus the whole
  oxc formatter for JS/TS/CSS beside its Svelte engine, where `tsv (ffi)` is a bare
  library). Read it as "what that tool ships."
- **rsvelte compiler**: the N-API addon behind the `rsvelte-parse` rows, and
  unscope-matched for the same reason — it carries the whole compiler plus
  `svelte2tsx`, HMR diffing and a resolver, where the rows measure only its parser.
- **swc**: N-API binding, and the **least** scope-matched native entry in the table:
  the `.node` is an entire compiler (transforms, minifier)
  where the row measures `parseSync` alone. Listed because a table that sizes every
  other alternative would read as hiding it.

The combined `oxc-parser+oxfmt (napi)` row sums both raw and gzipped sizes from the
parts; the gzipped sum slightly overstates wire size because the streams don't share
a dictionary, but it matches npm's two-tarball reality.

Compression is `gzip -c` (system default level 6), matching
`scripts/patch_npm_package.ts` — what `tar | gzip` and most npm publishers produce.
The tighter numbers cited in some perf-doc histories used `gzip -9` and run ~2–3%
smaller; both are recorded in [performance.md](performance.md) for the WASM
binaries. The gzipped column shows `—` when `gzip` isn't on PATH (raw size still
collects); `bench:deno:run` needs `--allow-run=git,gzip`, and gzip runs via
`node:child_process` `execFile` (portable across runtimes).

## Updating dependencies

**How resolution works on any machine.** `benches/js/package.json` pins the npm dep
versions (the single source of truth, consumed by every runtime) and
`package-lock.json` pins their integrity. **Run `npm run bench:install`** to
populate `node_modules` (`npm install` plus the force-fetch of the oxc wasi
binding). Deno reads that `node_modules` via `"nodeModulesDir": "manual"`; Node
and Bun read it directly. The Rust artifacts the bench builds (`tsv_ffi`, `tsv_napi`,
`tsv_wasm`) are pinned via `Cargo.lock`. A plain `npm install` prunes the oxc wasi
binding — re-run `bench:install`.

**Routine refresh** (alternative impls + infra — no fixture impact):

```bash
cd benches/js && npm outdated   # current vs latest
# bump the version in benches/js/package.json, then:
npm run bench:install     # re-install at the new pins (+ re-fetch the oxc wasi binding)
deno task smoke           # confirm every impl still loads + formats (the run prints its check count)
npm run typecheck:js      # the wrapper types still line up with the new .d.ts
npm run bench             # regenerate report.{deno,node,bun}.* + combined report.{json,md}
# commit package.json + package-lock.json + results/report.*
```

These packages are free to bump independently — they're measured against, not baked
into fixtures. A **major** bump (e.g. `@biomejs/js-api` 4→6) can change a package's
*type* surface without breaking the runtime path smoke exercises, so the
`typecheck:js` step is the guard for those — it covers the whole harness, so a
wrapper for a newly-added impl is included without anyone remembering to list it.

⚠ **The oxc wasm binding is not a regular dep.** It's pure-wasm but its metadata
declares `cpu: wasm32`, so it lives in neither `dependencies` nor
`optionalDependencies` (both break or get pruned). It is pinned in `package.json`'s
`force_installed` map instead, which `install_deps.ts` force-fetches with
`--no-save` and `check_node_modules.ts` grades like any exact pin (a range there is
refused at the read). `binary_sizes.ts` reads it from `node_modules` (flat, no
version dir). One thing the exact pin does NOT buy: because `--no-save` keeps the
entry out of the lockfile, the binding's own dependency closure (`@napi-rs/wasm-runtime`
and what it pulls) resolves live on every `bench:install` — `package.json`'s
`//force_installed` note says why that is left as is.

⚠ **Its pin moves WITH `oxc-parser`'s, after a probe on every runtime.** oxc ships
every binding at one version, but the binding is a separate artifact with its own load
path, and Bun takes a different entry from Node and Deno (`benches/js/package.json`'s
`//oxc-wasi` note carries the entries and the `@emnapi/core` mismatch that has kept the
row out of Bun's report at other pins). A candidate that fails on Node or Deno holds the binding's pin
back rather than the native `oxc-parser` row. An unloadable impl is ABSENT, not fatal, so a bad pin fails
nothing and the published TABLES carry no trace — only the report's JSON
`unavailable` list records the cause, which nobody reads unless they already
suspect a loss. So a bump of the binding's pin is the one routine bump
with a re-probe attached. While the two pins differ, the report prints both
versions, and the `oxc-parser`↔`oxc-parser-wasm` variant-parity warning compares two
oxc versions, not just two bindings.

**Probe the CANDIDATE, not the installed binding.** A bare
`import('@oxc-parser/binding-wasm32-wasi')` resolves whatever is in `node_modules`
— the old version until the pin moves — so as a pre-check it always passes and
proves nothing. Fetch the candidate explicitly first (`--no-save`, so a
failed probe leaves `package.json` untouched):

```bash
cd benches/js
npm install @oxc-parser/binding-wasm32-wasi@<candidate> --force --no-save
node -e "import('@oxc-parser/binding-wasm32-wasi').then(() => console.log('wasi binding loads'), (e) => { console.error(e.message); process.exit(1) })"
deno eval --no-lock "import('@oxc-parser/binding-wasm32-wasi').then(() => console.log('wasi binding loads'), (e) => { console.error(e.message); Deno.exit(1) })"
bun -e "import('@oxc-parser/binding-wasm32-wasi/parser.wasi-browser.js').then(() => console.log('wasi binding loads'), (e) => { console.error(e.message); process.exit(1) })"
```

Each line imports the entry its runtime takes in `lib/oxc_wasm.ts`. The rejection
handler is the point: without it a load failure surfaces as an unhandled rejection
rather than the one line naming the cause. Raise the `force_installed` pin once the
Node and Deno lines exit 0 (a Bun failure drops only Bun's row — the `//oxc-wasi`
note), then `npm run bench:install` to put the
tree back in agreement with `package.json`.

The `deno task smoke` step above is the backstop: it names every impl that failed
to load (`Unavailable (N) — no rows to check`) and qualifies its pass count with
the shortfall, so a silently-dropped row shows up there instead of as a smaller
table nobody diffed. It smokes the **Deno** loader only, though, and each runtime
loads its own binding (`smoke:node`, `smoke:bun`, once the block's `npm run bench` step has
built their artifacts) — a break confined to another runtime surfaces a step later,
as an `unavailable` entry in that runtime's report plus the ⚠ the bench prints when
it publishes one short of an impl. The oxc wasi break above is
not one of those: it fails under Deno and Node alike, so the Deno smoke sees it.

### Canonical baseline is coupled

**Do NOT bump it as routine.** The five canonical packages (`prettier`, `svelte`,
`acorn`, `@sveltejs/acorn-typescript`, `prettier-plugin-svelte`) are also pinned in
`crates/tsv_debug/sidecar/package.json`, the package of the sidecar that generates
every fixture's `expected.json` and `output_prettier.svelte`, and its
`package-lock.json` pins the whole tree beneath them. The two pin sets
**must stay identical**: the bench has to measure against the same
parser/formatter that defines fixture correctness. Agreement across all pin sites
(the sidecar's `package.json`, its lock — which installs each once, flat, and also pins
the manifest-less transitives, `LOCKED_TRANSITIVE` — and `benches/js/package.json`) —
and the prettier OPTIONS, which the bench's
`PRETTIER_OPTIONS` (`benches/js/lib/canonical.ts`) and the sidecar's inline call must spell
identically — is enforced by `npm run pins:audit`
(`scripts/check_canonical_pins.ts --pins`, gated in `npm run check`).

**Checkout alignment** is the same script's other mode (`npm run
pins:audit:checkouts`), gated in `npm run conformance` and reported by `doctor`: a
present `../svelte` / `../acorn-typescript` checkout whose version differs from its
pin FAILS (absent checkouts are skipped, so a machine without the clones still
passes). Align the checkout to the pinned tag, or bump the pins deliberately. The
two modes are split because they assert different KINDS of fact (full reference:
[audits.md §Canonical-Pin Agreement Audit](audits.md#canonical-pin-agreement-audit-pinsaudit)
and [§Checkout-Alignment Audit](audits.md#checkout-alignment-audit-pinsauditcheckouts)): pin agreement is a
**repo** fact that invalidates the fixture grading `cargo test` does, so it gates the
committed tree; alignment is an **environment** fact about suites nothing in `npm
run check` reads, so a skew there would halt that chain without invalidating a
single committed-tree verdict. `../prettier` is not gated (its suites' oracle output
is computed live per file and the checkout rides `-dev` versions); `doctor` reports
it.

Bumping any of the five re-baselines the entire fixture corpus, so it is one
deliberate sequence — shown for `svelte`; a bump of the other four skips the
compile-fixture step, and an `@sveltejs/acorn-typescript` bump moves
`../acorn-typescript` instead:

```bash
# 1. edit the pin sites in lockstep: benches/js/package.json + crates/tsv_debug/sidecar/package.json
#    (the `//canonical-sync` note in benches/js/package.json restates this)
npm run bench:install              # benches/js node_modules at the new pin
npm run pins:lock                  # the sidecar lock (network; --allow-fresh only for a <24h-old release)
npm ci --prefix crates/tsv_debug/sidecar  # the sidecar refuses an install that isn't its lock's
npm run pins:audit                 # fails until LOCKED_TRANSITIVE matches the regenerated lock
# 2. the suite checkout to the release tag (pins:audit:checkouts fails until it matches)
git -C ../svelte fetch --tags && git -C ../svelte checkout svelte@<version>
# 3. both fixture trees
npm run fixtures:update            # review the churn
npm run compile:fixtures:validate    # an oracle-freshness failure is a stale expected_server.js:
#   re-init it with `npm run compile:fixtures:init -- <dir>` (bare re-reads its input.svelte);
#   a parity failure that survives the re-init is tsv's compiler behind the oracle
# 4. the sidecar-cadence gates, which name every count that moved
npm run conformance                # checkouts, suite pins, both fixture trees, the fixtures
#   gates, corpus parse/format, render:audit
npm run compile:validation         # not in `conformance`; `:update` re-pins only an explained move
# 5. (svelte only) the parse swap's adapter: re-read the checks it copies from Svelte
#    (benches/js/lib/svelte_swap_adapter.js) against the new release, move ADAPTER_SVELTE_VERSION
#    (benches/js/lib/svelte_swap.ts), then npm run compile:via-tsv — until then the swap refuses
#    the new Svelte, and with it compile:via-tsv and bench:compile
# 6. prose that restated the old pin (below)
rg '<old>' --glob '!benches/js/results/**'
```

A count that moves is re-pinned in `benches/js/lib/gate_counts.ts` per
[gate_counts.md §Update ritual](gate_counts.md#update-ritual) — the constant, its
`X → Y` attribution, a harvest pin's `oracle svelte@…` provenance, and the
checkout's id in `GATE_CHECKOUT_IDS`, in one change. `bench:pins:suites` needs no
`--force`: the reject harvests stamp the oracle version, so a new pin re-grades them.

**Fixture churn is only one of three ways an oracle bump lands, and the third is
ungated.** Read each upstream commit's source diff *and* the regression fixture it
ships, then run those constructs through tsv, the new oracle, and real tsc —
comparing the wire **trees** — keys, values, where each comment attaches — not just
accept/reject (key order is tsv's own, so an oracle that reorders a node's keys moves no
fixture; one that reorders its child-bearing keys fails `schema:audit` (where a fixture holds the type with both keys) once `fixtures:update`
has regenerated the oracle files it reads):

- an upstream **bug fix** retires a tsv correction — divergence fixtures collapse,
  and `fixtures:update` shows you exactly which;
- an upstream **widening** exposes a tsv over-rejection — `conformance:ts-fixtures`
  names it, because the fix ships its own test-suite entry (which also moves that
  gate's `scanned`/`both_accept` pins, re-measured per its update ritual);
- an upstream **loosening** converts a construct both sides used to reject into a
  live divergence. **Nothing sees this** — there is no suite entry for a rejection
  that merely stopped happening, so no gate has an input for it. The only way to
  find it is a hand sweep of the fix's feature area.

A bump can equally make a construct newly *reachable* in tsv, which is how one trips
`gaps:audit` with a NEW comment-gap shape. Treat that as the real drop or
double-print it reports, not as a prompt to re-pin: the fixture didn't find a
pre-existing bug, the parser change put a printer seam in reach for the first time.

**Step 6 greps the repo for the OLD version string.** Nothing gates this, and it is
the step that gets skipped. Prose that restates the pin ("pinned at svelte X",
"valid at the X pin", "the pinned oracle (svelte X) throws") duplicates a value that
just moved and goes silently wrong; a single past bump left five such claims behind
across `docs/` and two crates. A **past**-version mention is different and stays true — "Prettier
3.9.5 tightened it", a fixture README explaining which release changed a behavior —
so this cannot be a lint, only a read. Prefer pointing at the sidecar's `package.json`
over restating the number.

Steps 3 and 4 are there because `npm run check` covers none of what they grade —
each is sidecar-dependent. `check` runs only the compile fixtures' sidecar-free
slice, which grades tsv against the committed `expected_server.js` and so stays
green while the oracle moves away from both; the validation ratchet's
`ORACLE-ERROR` line is a claim about oracle behavior, held "until the pin moves";
and `SVELTE_REJECTS_PIN` / `CSS_REJECTS_PIN` count what the oracle rejects. A
release's `conformance` run would catch most of it, at the worst moment for the
diagnosis. Svelte-source line anchors in
[checklist_svelte_compiler.md](checklist_svelte_compiler.md) are the one thing no
step reaches — nothing gates a line number, so spot-check a few.
