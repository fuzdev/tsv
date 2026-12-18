# tsv conformance benchmark results (parse)

**Runtime:** node

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · node 26.15.1

**Corpus kind:** conformance — fixtures-only corpus (disjoint from perf; a suite with a validity oracle or harness filtered to what it calls valid), parse groups only; per-tool Coverage lines only (coverage-only run — timed throughput skipped)

**Date:** 2026-12-18T01:57:34.532Z — tsv 0.13.0 (b67d8d4e)

**Corpus:** 4705 Svelte (1.1 MB), 53386 TypeScript (70.8 MB), 22454 CSS (7.7 MB) — 80545 files, 79.6 MB total

**Native build:** the native tsv rows (N-API, under Node/Bun) measure the N-API addon's profile-guided build, trained on the corpus snapshot's `origin: own` collections — whose overlap with this run’s corpus is not computable here (no snapshot collection in it) (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Sources:** ../prettier-plugin-svelte/test (328), ../prettier/tests/format/typescript (630), ../prettier/tests/format/js (780), ../prettier/tests/format/css (143), ../prettier/tests/format/html (88), ../svelte/packages/svelte/tests (4613), benches/js/.cache/wpt_css (22127), benches/js/.cache/test262_files.json (43739), benches/js/.cache/ts_repo_files.json (8097)

**Excluded by cache:** canonical-reject (148), prettier-jsx (42)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.10.2, prettier-plugin-svelte@4.2.0, oxc-parser@0.163.0, oxfmt@0.83.0, yuku@0.30.2, @biomejs/wasm-bundler@2.6.11, @dprint/typescript@0.104.2, dprint-plugin-malva@0.16.2, dprint-plugin-markup@0.28.0, postcss@8.5.35, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.31, typescript@6.0.3

**Excluded here:** tsv+locations — the default parse with `loc` built in JS as its tape is decoded (the packages’ `{locations: true}`), a consumer-cost row measured on the perf corpus. The parse it runs is tsv’s, so its coverage is that row’s.

**Excluded here:** tsv-wasm+locations — the same consumer-cost row over the WASM binding; its coverage is tsv-wasm’s.

**Added here:** tsc — the TypeScript compiler’s own parser, a verdict rather than a speed, so it carries no row on the throughput surface. Its parser is error-recovering (`createSourceFile` never throws), so an accept means zero `parseDiagnostics`. On the tsc corpus it is the ORACLE that selected those files — 100% by construction, like svelte/compiler on the Svelte set — and an independent parser on every other source, which is what the per-source tables below are for. Coverage counts accepts and so cannot show over-acceptance; that axis is `npm run ts-repo:over-acceptance`.

**Added here:** oxc-parser+semantic — oxc-parser with `showSemanticErrors`, the opt-in pass that reports early errors its parser leaves. It costs a second walk, so it carries no row on the throughput surface. Its coverage reads lower than oxc-parser’s mostly on the tsc corpus, whose files tsc’s PARSER chose: most of the files the pass refuses there hold an error tsc’s checker reports too, so a lower cell there is largely correct refusals, not gaps.

**Added here:** yuku+semantic — yuku with `semanticErrors`, the same kind of opt-in pass, its coverage lower on the tsc corpus for the same reason. tsv has no counterpart to either. On test262’s negatives both passes refuse every input but the regular-expression pattern errors, which neither validates, so their two cells there can tie exactly.

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

## parse/svelte

**Coverage:** svelte/compiler 4705/4705 (100%), tsv 4705/4705 (100%), tsv-wasm 4705/4705 (100%), tsv-wasm-internal 4705/4705 (100%), rsvelte-parse 4705/4705 (100%), rsvelte-parse-skip-expr-loc 4705/4705 (100%)

## parse/typescript

**Coverage:** acorn-typescript 52671/53386 (98%), tsv 53278/53386 (99%), tsv-wasm 53278/53386 (99%), tsv-wasm-internal 53278/53386 (99%), oxc-parser 53237/53386 (99%), oxc-parser-wasm 53237/53386 (99%), oxc-parser-raw 53237/53386 (99%), tsc 53306/53386 (99%), yuku 53238/53386 (99%), yuku-wasm 53238/53386 (99%), oxc-parser+semantic 52957/53386 (99%), yuku+semantic 53033/53386 (99%), swc 53176/53386 (99%)

## parse/css

**Coverage:** svelte/compiler 22247/22454 (99%), tsv 22304/22454 (99%), tsv-wasm 22304/22454 (99%), tsv-wasm-internal 22304/22454 (99%), postcss 22366/22454 (99%)

### parse/svelte by corpus source

| Source | Files | svelte/compiler | tsv | tsv-wasm | tsv-wasm-internal | rsvelte-parse | rsvelte-parse-skip-expr-loc |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `../prettier-plugin-svelte/test` | 328 | 328 (100%) | 328 (100%) | 328 (100%) | 328 (100%) | 328 (100%) | 328 (100%) |
| `../prettier/tests/format/html` | 88 | 88 (100%) | 88 (100%) | 88 (100%) | 88 (100%) | 88 (100%) | 88 (100%) |
| `../svelte/packages/svelte/tests` | 4289 | 4289 (100%) | 4289 (100%) | 4289 (100%) | 4289 (100%) | 4289 (100%) | 4289 (100%) |

### parse/typescript by corpus source

| Source | Files | acorn-typescript | tsv | tsv-wasm | tsv-wasm-internal | oxc-parser | oxc-parser-wasm | oxc-parser-raw | tsc | yuku | yuku-wasm | oxc-parser+semantic | yuku+semantic | swc |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `../prettier/tests/format/typescript` | 630 | 554 (87%), 1 at script | 624 (99%), 1 at script | 624 (99%), 1 at script | 624 (99%), 1 at script | 604 (95%) | 604 (95%) | 604 (95%) | 629 (99%) | 618 (98%), 1 at script | 618 (98%), 1 at script | 551 (87%), 2 at script | 580 (92%), 1 at script | 602 (95%), 1 at script |
| `../prettier/tests/format/js` | 780 | 727 (93%), 36 at script | 759 (97%), 12 at script | 759 (97%), 12 at script | 759 (97%), 12 at script | 773 (99%), 2 at script | 773 (99%), 2 at script | 773 (99%), 2 at script | 763 (97%) | 772 (98%), 4 at script | 772 (98%), 4 at script | 761 (97%), 37 at script | 758 (97%), 37 at script | 767 (98%), 26 at script |
| `../svelte/packages/svelte/tests` | 140 | 140 (100%) | 140 (100%) | 140 (100%) | 140 (100%) | 140 (100%) | 140 (100%) | 140 (100%) | 140 (100%) | 140 (100%) | 140 (100%) | 140 (100%) | 140 (100%) | 140 (100%) |
| `benches/js/.cache/test262_files.json` | 43739 | 43478 (99%) | 43739 (100%) | 43739 (100%) | 43739 (100%) | 43739 (100%) | 43739 (100%) | 43739 (100%) | 43677 (99%) | 43716 (99%) | 43716 (99%) | 43739 (100%) | 43716 (99%) | 43733 (99%) |
| `benches/js/.cache/ts_repo_files.json` | 8097 | 7772 (95%) | 8016 (98%) | 8016 (98%) | 8016 (98%) | 7981 (98%) | 7981 (98%) | 7981 (98%) | 8097 (100%) | 7992 (98%) | 7992 (98%) | 7766 (95%) | 7839 (96%) | 7934 (97%) |

### parse/css by corpus source

| Source | Files | svelte/compiler | tsv | tsv-wasm | tsv-wasm-internal | postcss |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `../prettier/tests/format/css` | 143 | 122 (85%) | 126 (88%) | 126 (88%) | 126 (88%) | 143 (100%) |
| `../svelte/packages/svelte/tests` | 184 | 184 (100%) | 184 (100%) | 184 (100%) | 184 (100%) | 184 (100%) |
| `benches/js/.cache/wpt_css` | 22127 | 21941 (99%) | 21994 (99%) | 21994 (99%) | 21994 (99%) | 22039 (99%) |

### parse/typescript must-reject inputs

| Reject set | Inputs | acorn-typescript | tsv | tsv-wasm | tsv-wasm-internal | oxc-parser | oxc-parser-wasm | oxc-parser-raw | tsc | yuku | yuku-wasm | oxc-parser+semantic | yuku+semantic | swc |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `benches/js/.cache/test262_negatives.json` | 4535 | 4503 (99%) | 2446 (53%) | 2446 (53%) | 2446 (53%) | 2791 (61%) | 2791 (61%) | 2791 (61%) | 1183 (26%) | 2796 (61%) | 2796 (61%) | 4179 (92%) | 4179 (92%) | 3061 (67%) |
| `benches/js/.cache/ts_repo_rejects.json` | 519 | 510 (98%) | 498 (95%) | 498 (95%) | 498 (95%) | 506 (97%) | 506 (97%) | 506 (97%) | 519 (100%) | 502 (96%) | 502 (96%) | 516 (99%) | 512 (98%) | 499 (96%) |

`benches/js/.cache/test262_negatives.json` mixes early errors (static semantics) in with grammar errors, and test262 does not say which is which: a parser that defers early errors refuses only part of it by design. Like the positive set, it is cut to the tests tsv’s runner grades (Annex B and the other out-of-scope tests dropped).

`benches/js/.cache/ts_repo_rejects.json` is what `tsc`'s own parser refuses, so its `tsc` cell is 100% by construction.

**The test262 source is tsv-scope-filtered, and it favors tsv.** The cache the `test262` source reads is the expected-positive subset of the tests tsv’s own runner GRADES — `test262 --emit-manifest` (`crates/tsv_debug/src/test262/`) drops the tests outside tsv’s scope before the split, every Annex B `noStrict` positive among them, a grammar tsv declines as a non-browser host and that acorn, oxc, swc, tsc and yuku all parse. So tsv reads 100% on that source by construction, the way tsc does on the tsc corpus and svelte/compiler on the Svelte set, and a rival’s number there is its rate on tsv’s slice, not on test262. The positive/negative split itself is tool-neutral; the graded subset it starts from is not.

## Binary Sizes

| Binary | Size | of which JS | Gzipped | vs tsv | vs tsv (gz) |
| --- | ---: | ---: | ---: | ---: | ---: |
| tsv-format-wasm | 3.1 MB | 14.7 KB | 1.2 MB | 0.9x | 0.9x |
| tsv-parse-wasm | 1.3 MB | 195.4 KB | 479.4 KB | 0.4x | 0.4x |
| tsv-wasm | 3.6 MB | 204.6 KB | 1.3 MB | — | — |
| biome (wasm) | 66.6 MB | 12.8 KB | 18.3 MB | 18.7x | 13.7x |
| dprint (wasm) | 3.7 MB | 13.7 KB | 1.1 MB | 1.0x | 0.8x |
| oxc-parser (wasm) | 2.2 MB | 301.5 KB | 695.1 KB | 0.6x | 0.5x |
| yuku (wasm) | 1.8 MB | 208.2 KB | 453.3 KB | 0.5x | 0.3x |
| malva (wasm) | 1.7 MB | — | 434.1 KB | 0.5x | 0.3x |
| markup_fmt (wasm) | 2.0 MB | — | 568.1 KB | 0.6x | 0.4x |
| tsv (ffi) | 5.4 MB | — | 2.7 MB | 1.0x | 1.0x |
| tsv format (ffi) | 4.1 MB | — | 1.9 MB | 0.7x | 0.7x |
| tsv parse (ffi) | 2.1 MB | — | 948.3 KB | 0.4x | 0.3x |
| tsv (napi) | 5.7 MB | 194.0 KB | 2.8 MB | — | — |
| oxc-parser+oxfmt (napi) | 20.3 MB | 7.6 MB | 7.6 MB | 3.5x | 2.7x |
| oxc-parser (napi) | 2.9 MB | 25.7 KB | 1.3 MB | 0.5x | 0.5x |
| oxfmt (napi) | 17.4 MB | 7.5 MB | 6.3 MB | 3.0x | 2.3x |
| yuku (napi) | 2.0 MB | 208.6 KB | 689.9 KB | 0.3x | 0.2x |
| rsvelte-fmt (binary) | 9.5 MB | — | 3.8 MB | 1.7x | 1.4x |
| rsvelte compiler (napi) | 18.3 MB | 36.1 KB | 7.6 MB | 3.2x | 2.7x |
| swc (napi) | 9.7 MB | 16.9 KB | 9.3 MB | 1.7x | 3.3x |
| svelte + acorn-typescript parsers (js bundle) | 500.5 KB | — | 124.9 KB | 0.1x | 0.1x |
| prettier + svelte plugin (js bundle) | 2.2 MB | — | 571.5 KB | 0.6x | 0.4x |
| prettier + parsers (js bundle) | 2.2 MB | — | 571.8 KB | 0.6x | 0.4x |

_`vs tsv` divides native rows by `tsv (napi)` — the binding this runtime benchmarks (FFI under Deno, N-API under Node/Bun), so the same artifact reads a different ratio in the deno and node/bun reports — and wasm and js-bundle rows by `tsv-wasm`, the portable artifact a JS bundle stands beside. Of tsv's native rows, `tsv (ffi)` and `tsv (napi)` are the profile-guided build the native rows time; `tsv format (ffi)` and `tsv parse (ffi)` are plain builds, sized only. Each size is the whole set a consumer loads: the binary plus a minified bundle of the JS entry beside it (`of which JS`; entries in `benches/js/size_bundles/js_*.ts`), and `vs tsv` compares those totals. Gzipped ≈ the artifact’s wire size (`gzip -c`, system default level; the `tsv (napi)` platform package also ships the `tsv` CLI binary, so its tarball is larger than this row). `vs tsv (gz)` compares gzipped bytes; `vs tsv` compares raw on-disk bytes. The `js bundle` rows are SYNTHESIZED, not shipped: the canonical tools publish no single artifact, so each is a minified, tree-shaken bundle of the minimum one capability needs (`benches/js/size_bundles/`), built by `deno bundle` during this run._

## Skipped Files

1222 files skipped, 2367 unique file+error combinations — Svelte 0, TypeScript 999, CSS 223 files.

**Per-benchmark skip counts:**
- parse/typescript: acorn-typescript: 715
- parse/typescript: oxc-parser+semantic: 429
- parse/typescript: yuku+semantic: 353
- parse/typescript: swc: 210
- parse/css: svelte/compiler: 207
- parse/css: tsv: 150
- parse/css: tsv-wasm: 150
- parse/css: tsv-wasm-internal: 150
- parse/typescript: oxc-parser: 149
- parse/typescript: oxc-parser-wasm: 149
- parse/typescript: oxc-parser-raw: 149
- parse/typescript: yuku: 148
- parse/typescript: yuku-wasm: 148
- parse/typescript: tsv: 108
- parse/typescript: tsv-wasm: 108
- parse/typescript: tsv-wasm-internal: 108
- parse/css: postcss: 88
- parse/typescript: tsc: 80

_Per-file detail omitted. Re-run with `--verbose` to include error messages and failure sets per file._
