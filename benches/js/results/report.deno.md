# tsv benchmark results

**Runtime:** deno

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · deno 2.9.8

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-12-14T12:32:14.031Z — tsv 0.12.0 (5d661fb7)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@6400a41c7](https://github.com/fuzdev/corpora/tree/6400a41c71973f5fef0056e417c3390a20f9a5f6) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (FFI, under Deno) measure the FFI library's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The FFI library's profile is its own: the library itself, in process under Deno through the bench’s own FFI wrapper — every export on every file: the JSON parse, the tape route (the tape export and its decode), parse_internal and format. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.10.2, prettier-plugin-svelte@4.2.0, oxc-parser@0.162.0, oxfmt@0.82.0, yuku@0.30.2, @biomejs/wasm-bundler@2.6.11, @dprint/typescript@0.104.2, dprint-plugin-malva@0.16.2, dprint-plugin-markup@0.28.0, postcss@8.5.35, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.30

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.5% apart at the median, 2.1% at the 95th percentile and 5.3% at most (141 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.44       | 23  | 693.28   | 696.61   | 704.82   | 706.29   | 706.71   | 681.30   | 706.76   | baseline                     | baseline |
| tsv                         | 17.92      | 256 | 55.77    | 56.07    | 56.50    | 56.91    | 65.63    | 55.11    | 72.42    | 12.4x                        | 12.4x    |
| tsv-wasm                    | 9.94       | 147 | 100.56   | 100.88   | 101.45   | 101.56   | 102.16   | 99.75    | 102.19   | 6.89x                        | 6.89x    |
| tsv+locations               | 12.75      | 187 | 78.36    | 78.83    | 79.35    | 79.58    | 80.84    | 77.56    | 81.66    | 8.84x                        | 8.85x    |
| tsv-wasm+locations          | 7.96       | 117 | 125.45   | 126.09   | 126.66   | 126.95   | 127.52   | 124.44   | 127.67   | 5.52x                        | 5.53x    |
| tsv-internal                | 44.37      | 636 | 22.51    | 22.64    | 22.81    | 22.95    | 23.21    | 22.26    | 23.75    | 30.8x                        | 30.8x    |
| tsv-wasm-internal           | 20.52      | 287 | 48.75    | 48.90    | 49.16    | 49.38    | 49.80    | 48.29    | 50.31    | 14.2x                        | 14.2x    |
| rsvelte-parse               | 0.97       | 21  | 1030.21  | 1038.90  | 1042.05  | 1044.66  | 1046.07  | 1023.21  | 1046.41  | 0.67x                        | 0.67x    |
| rsvelte-parse-skip-expr-loc | 1.65       | 27  | 604.50   | 606.81   | 607.52   | 607.91   | 608.96   | 601.94   | 609.27   | 1.15x                        | 1.15x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 6.3 MB/s, tsv 78.5 MB/s, tsv-wasm 43.5 MB/s, tsv+locations 55.9 MB/s, tsv-wasm+locations 34.9 MB/s, tsv-internal 194.4 MB/s, tsv-wasm-internal 89.9 MB/s, rsvelte-parse 4.2 MB/s, rsvelte-parse-skip-expr-loc 7.2 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.5x tsv-internal, tsv-wasm 2.1x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.09       | 24  | 10.62   | 10.72   | 10.77   | 10.78   | 10.79   | 10.44   | 10.79   | baseline              | baseline |
| tsv        | 12.91      | 185 | 0.08    | 0.08    | 0.08    | 0.08    | 0.08    | 0.08    | 0.08    | 137.3x                | 137.2x   |
| tsv-wasm   | 5.14       | 75  | 0.19    | 0.20    | 0.20    | 0.20    | 0.20    | 0.19    | 0.20    | 54.6x                 | 54.7x    |
| oxfmt      | 0.09       | 24  | 10.58   | 10.61   | 10.63   | 10.65   | 10.65   | 10.41   | 10.65   | 1.01x                 | 1.00x    |
| biome-wasm | 0.61       | 24  | 1.65    | 1.66    | 1.67    | 1.68    | 1.68    | 1.63    | 1.68    | 6.43x                 | 6.42x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.4 MB/s, tsv 56.5 MB/s, tsv-wasm 22.5 MB/s, oxfmt 0.4 MB/s, biome-wasm 2.6 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2313/2331 (99%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.58       | 24  | 1688.33  | 1760.36  | 1768.45  | 1776.04  | 1780.86  | 1669.78  | 1781.97  | baseline                      | baseline |
| tsv                | 3.91       | 59  | 256.12   | 256.92   | 257.44   | 257.75   | 258.71   | 252.81   | 259.44   | 6.69x                         | 6.59x    |
| tsv-wasm           | 2.21       | 36  | 452.58   | 453.35   | 454.28   | 454.82   | 455.63   | 450.28   | 455.80   | 3.78x                         | 3.73x    |
| tsv+locations      | 2.77       | 41  | 361.95   | 362.92   | 363.97   | 364.71   | 365.85   | 356.70   | 366.42   | 4.73x                         | 4.66x    |
| tsv-wasm+locations | 1.80       | 29  | 554.39   | 555.90   | 557.37   | 558.24   | 559.27   | 551.03   | 559.56   | 3.08x                         | 3.05x    |
| tsv-internal       | 8.78       | 132 | 113.81   | 114.13   | 114.61   | 114.84   | 115.45   | 112.97   | 115.59   | 15.0x                         | 14.8x    |
| tsv-wasm-internal  | 4.10       | 61  | 244.05   | 244.57   | 245.12   | 245.56   | 246.20   | 242.60   | 246.46   | 7.01x                         | 6.92x    |
| oxc-parser         | 0.51       | 24  | 1943.44  | 1966.88  | 1977.31  | 1978.20  | 1983.15  | 1924.35  | 1984.63  | 0.88x                         | 0.87x    |
| oxc-parser-wasm    | 0.48       | 24  | 2069.02  | 2076.53  | 2083.55  | 2086.41  | 2089.73  | 2058.48  | 2090.71  | 0.83x                         | 0.82x    |
| oxc-parser-raw     | 2.13       | 33  | 468.31   | 481.54   | 486.16   | 489.34   | 490.54   | 450.53   | 490.95   | 3.64x                         | 3.61x    |
| yuku               | 3.96       | 53  | 252.16   | 254.66   | 257.30   | 258.48   | 260.26   | 249.10   | 260.78   | 6.78x                         | 6.70x    |
| yuku-wasm          | 1.88       | 29  | 530.71   | 538.11   | 541.14   | 542.45   | 543.21   | 527.27   | 543.51   | 3.21x                         | 3.18x    |
| swc                | 0.41       | 24  | 2414.04  | 2417.76  | 2419.93  | 2421.84  | 2422.29  | 2404.85  | 2422.36  | 0.71x                         | 0.70x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 15.8 MB/s, tsv 105.5 MB/s, tsv-wasm 59.6 MB/s, tsv+locations 74.7 MB/s, tsv-wasm+locations 48.6 MB/s, tsv-internal 237.0 MB/s, tsv-wasm-internal 110.5 MB/s, oxc-parser 13.8 MB/s, oxc-parser-wasm 13.0 MB/s, oxc-parser-raw 57.4 MB/s, yuku 106.9 MB/s, yuku-wasm 50.6 MB/s, swc 11.2 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-internal 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), oxc-parser-raw 5700/5700 (100%), yuku 5700/5700 (100%), yuku-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.2x tsv-internal, tsv-wasm 1.9x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.05       | 24 | 20.02   | 20.24   | 20.33   | 20.37   | 20.38   | 19.59   | 20.39   | baseline              | baseline |
| tsv         | 2.38       | 33 | 0.42    | 0.42    | 0.42    | 0.42    | 0.42    | 0.42    | 0.42    | 47.7x                 | 47.7x    |
| tsv-wasm    | 1.03       | 22 | 0.97    | 0.98    | 0.98    | 0.98    | 0.98    | 0.97    | 0.98    | 20.5x                 | 20.5x    |
| oxfmt       | 0.93       | 24 | 1.08    | 1.09    | 1.10    | 1.10    | 1.10    | 1.06    | 1.10    | 18.6x                 | 18.6x    |
| biome-wasm  | 0.19       | 21 | 5.27    | 5.29    | 5.30    | 5.32    | 5.32    | 5.26    | 5.32    | 3.79x                 | 3.80x    |
| dprint-wasm | 0.54       | 24 | 1.84    | 1.87    | 1.87    | 1.87    | 1.88    | 1.83    | 1.88    | 10.8x                 | 10.9x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.3 MB/s, tsv 64.3 MB/s, tsv-wasm 27.7 MB/s, oxfmt 25.1 MB/s, biome-wasm 5.1 MB/s, dprint-wasm 14.6 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 51.23      | 766  | 19.42    | 19.85    | 20.10    | 20.30    | 20.79    | 18.70    | 21.88    | baseline                     | baseline |
| tsv                | 145.86     | 1871 | 6.85     | 6.95     | 7.06     | 7.23     | 7.44     | 6.74     | 9.27     | 2.85x                        | 2.84x    |
| tsv-wasm           | 84.04      | 1129 | 11.89    | 12.00    | 12.15    | 12.29    | 12.55    | 11.72    | 16.12    | 1.64x                        | 1.63x    |
| tsv+locations      | 108.64     | 1452 | 9.20     | 9.35     | 9.90     | 10.09    | 10.36    | 8.92     | 11.80    | 2.12x                        | 2.11x    |
| tsv-wasm+locations | 70.63      | 1047 | 14.15    | 14.27    | 14.38    | 14.48    | 14.93    | 13.84    | 15.84    | 1.38x                        | 1.37x    |
| tsv-internal       | 263.16     | 3601 | 3.80     | 3.82     | 3.84     | 3.87     | 3.95     | 3.75     | 5.79     | 5.14x                        | 5.11x    |
| tsv-wasm-internal  | 127.36     | 1771 | 7.85     | 7.88     | 7.91     | 7.94     | 8.08     | 7.79     | 9.16     | 2.49x                        | 2.47x    |
| postcss            | 46.04      | 668  | 21.62    | 22.08    | 22.26    | 22.38    | 22.71    | 21.21    | 23.78    | 0.90x                        | 0.90x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 39.9 MB/s, tsv 113.5 MB/s, tsv-wasm 65.4 MB/s, tsv+locations 84.5 MB/s, tsv-wasm+locations 54.9 MB/s, tsv-internal 204.7 MB/s, tsv-wasm-internal 99.1 MB/s, postcss 35.8 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 1.8x tsv-internal, tsv-wasm 1.5x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 0.98       | 23   | 1022.39  | 1032.16  | 1039.20  | 1042.79  | 1043.25  | 971.84   | 1043.29  | baseline              | baseline |
| tsv        | 138.13     | 1944 | 7.23     | 7.28     | 7.35     | 7.41     | 7.54     | 7.13     | 9.66     | 140.3x                | 141.4x   |
| tsv-wasm   | 66.90      | 941  | 14.93    | 15.01    | 15.08    | 15.16    | 15.48    | 14.84    | 17.49    | 68.0x                 | 68.5x    |
| oxfmt      | 32.04      | 476  | 31.24    | 31.61    | 32.00    | 32.36    | 33.06    | 29.76    | 33.77    | 32.5x                 | 32.7x    |
| biome-wasm | 6.37       | 85   | 156.57   | 158.33   | 163.05   | 164.94   | 166.20   | 153.16   | 166.61   | 6.47x                 | 6.53x    |
| malva-wasm | 24.85      | 350  | 40.27    | 40.41    | 40.63    | 40.84    | 41.02    | 39.82    | 44.17    | 25.2x                 | 25.4x    |

**Files (intersection):** 188

**Throughput:** prettier 0.7 MB/s, tsv 101.0 MB/s, tsv-wasm 48.9 MB/s, oxfmt 23.4 MB/s, biome-wasm 4.7 MB/s, malva-wasm 18.2 MB/s

**Coverage:** prettier 192/192 (100%), tsv 192/192 (100%), tsv-wasm 192/192 (100%), oxfmt 192/192 (100%), biome-wasm 189/192 (98%), malva-wasm 191/192 (99%)

**Omitted from every row's timed set:** 4 of 192 files, 6.0% of the group's bytes (2.1% of its files) — by row: biome-wasm 3 (1 tool_limit, 2 harvest_artifact); malva-wasm 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

_Note: every `Nx` is speedup form — values > 1 mean self is faster. File counts come from the per-group `Files (intersection):` / `Coverage:` lines and the Comparisons table row labels._

## Binary Sizes

| Binary | Size | of which JS | Gzipped | vs tsv | vs tsv (gz) |
| --- | ---: | ---: | ---: | ---: | ---: |
| tsv-format-wasm | 3.1 MB | 14.7 KB | 1.2 MB | 0.9x | 0.9x |
| tsv-parse-wasm | 1.3 MB | 194.8 KB | 476.3 KB | 0.4x | 0.4x |
| tsv-wasm | 3.5 MB | 204.1 KB | 1.3 MB | — | — |
| biome (wasm) | 66.6 MB | 12.8 KB | 18.3 MB | 18.8x | 13.8x |
| dprint (wasm) | 3.7 MB | 13.7 KB | 1.1 MB | 1.0x | 0.8x |
| oxc-parser (wasm) | 2.2 MB | 301.2 KB | 688.4 KB | 0.6x | 0.5x |
| yuku (wasm) | 1.8 MB | 208.2 KB | 453.3 KB | 0.5x | 0.3x |
| malva (wasm) | 1.7 MB | — | 434.1 KB | 0.5x | 0.3x |
| markup_fmt (wasm) | 2.0 MB | — | 568.1 KB | 0.6x | 0.4x |
| tsv (ffi) | 5.4 MB | — | 2.7 MB | — | — |
| oxc-parser+oxfmt (napi) | 20.2 MB | 7.6 MB | 7.5 MB | 3.7x | 2.8x |
| tsv format (ffi) | 4.0 MB | — | 1.9 MB | 0.7x | 0.7x |
| tsv parse (ffi) | 2.1 MB | — | 943.3 KB | 0.4x | 0.4x |
| tsv (napi) | 5.7 MB | 193.0 KB | 2.8 MB | 1.1x | 1.0x |
| oxc-parser (napi) | 2.8 MB | 25.7 KB | 1.2 MB | 0.5x | 0.5x |
| oxfmt (napi) | 17.4 MB | 7.5 MB | 6.3 MB | 3.2x | 2.3x |
| yuku (napi) | 2.0 MB | 208.6 KB | 689.9 KB | 0.4x | 0.3x |
| rsvelte-fmt (binary) | 9.5 MB | — | 3.8 MB | 1.8x | 1.4x |
| rsvelte compiler (napi) | 18.3 MB | 36.1 KB | 7.6 MB | 3.4x | 2.8x |
| swc (napi) | 9.7 MB | 16.9 KB | 9.3 MB | 1.8x | 3.5x |
| svelte + acorn-typescript parsers (js bundle) | 500.5 KB | — | 124.9 KB | 0.1x | 0.1x |
| prettier + svelte plugin (js bundle) | 2.2 MB | — | 571.5 KB | 0.6x | 0.4x |
| prettier + parsers (js bundle) | 2.2 MB | — | 571.8 KB | 0.6x | 0.4x |

_`vs tsv` divides native rows by `tsv (ffi)` — the binding this runtime benchmarks (FFI under Deno, N-API under Node/Bun), so the same artifact reads a different ratio in the deno and node/bun reports — and wasm and js-bundle rows by `tsv-wasm`, the portable artifact a JS bundle stands beside. `tsv (ffi)` is a C library no JS loads, so against it a native row’s loader JS is counted on one side only. Of tsv's native rows, `tsv (ffi)` and `tsv (napi)` are the profile-guided build the native rows time; `tsv format (ffi)` and `tsv parse (ffi)` are plain builds, sized only. Each size is the whole set a consumer loads: the binary plus a minified bundle of the JS entry beside it (`of which JS`; entries in `benches/js/size_bundles/js_*.ts`), and `vs tsv` compares those totals. Gzipped ≈ the artifact’s wire size (`gzip -c`, system default level; the `tsv (napi)` platform package also ships the `tsv` CLI binary, so its tarball is larger than this row). `vs tsv (gz)` compares gzipped bytes; `vs tsv` compares raw on-disk bytes. The `js bundle` rows are SYNTHESIZED, not shipped: the canonical tools publish no single artifact, so each is a minified, tree-shaken bundle of the minimum one capability needs (`benches/js/size_bundles/`), built by `deno bundle` during this run._

## Comparisons to tsv (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **137.3x** prettier, **136.4x** oxfmt |
| format typescript (5699f) | **47.7x** prettier, **2.57x** oxfmt |
| format css (188f) | **140.3x** prettier, **4.31x** oxfmt |
| parse svelte (2331f) | **12.4x** svelte/compiler, **18.5x** rsvelte-parse |
| parse typescript (5698f) | **6.69x** acorn-typescript, **7.62x** oxc-parser, **1.84x** oxc-parser-raw, **0.99x** yuku, **9.43x** swc |
| parse css (192f) | **2.85x** svelte/compiler, **3.17x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **54.6x** prettier, **8.49x** biome-wasm |
| format typescript (5699f) | **20.5x** prettier, **5.42x** biome-wasm, **1.90x** dprint-wasm |
| format css (188f) | **68.0x** prettier, **10.5x** biome-wasm, **2.69x** malva-wasm |
| parse svelte (2331f) | **6.89x** svelte/compiler |
| parse typescript (5698f) | **3.78x** acorn-typescript, **4.58x** oxc-parser-wasm, **1.18x** yuku-wasm |
| parse css (192f) | **1.64x** svelte/compiler, **1.83x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. oxc-parser-raw is the same native parse as oxc-parser and hands JS the identical tree (byte parity graded per file), but crosses the boundary as a shared buffer that a generated JS deserializer builds the objects from instead of a JSON string — oxc’s undocumented `experimentalRawTransfer`. Deserialization is eager and complete before `parseSync` returns, so the row materializes the full tree like tsv’s default rows, by the same kind of transfer: tsv’s rows also cross as a binary buffer (the tape) written straight from the AST and built into objects by a generated decoder, as oxc’s does. Native only, and absent under Bun, where oxc does not support raw transfer. yuku (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to exactly oxc-parser’s length, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.41x, wasm 1.25x | typescript: native 1.41x, wasm 1.23x | css: native 1.34x, wasm 1.19x

## Unstable Rows

1 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| parse/typescript/acorn-typescript | 2.4% | 2.4% | +0.9% | 5.3% | 24/24 |

## Skipped Files

27 files skipped, 28 unique file+error combinations — Svelte 20, TypeScript 3, CSS 4 files.

**Per-benchmark skip counts:**
- format/svelte: markup-fmt-wasm: 18
- format/css: biome-wasm: 3
- format/svelte: biome-wasm: 2
- parse/typescript: acorn-typescript: 2
- parse/typescript: swc: 1
- format/typescript: biome-wasm: 1
- format/css: malva-wasm: 1

_Per-file detail omitted. Re-run with `--verbose` to include error messages and failure sets per file._
