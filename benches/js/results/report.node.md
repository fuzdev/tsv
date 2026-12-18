# tsv benchmark results

**Runtime:** node

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · node 26.15.1

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-12-18T00:09:25.068Z — tsv 0.13.0 (b67d8d4e)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@f4f0cf7cb](https://github.com/fuzdev/corpora/tree/f4f0cf7cbcfff5d534d032ca9c9e05697a28b7b3) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (N-API, under Node/Bun) measure the N-API addon's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.10.2, prettier-plugin-svelte@4.2.0, oxc-parser@0.163.0, oxfmt@0.83.0, yuku@0.30.2, @biomejs/wasm-bundler@2.6.11, @dprint/typescript@0.104.2, dprint-plugin-malva@0.16.2, dprint-plugin-markup@0.28.0, postcss@8.5.35, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.31

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.5% apart at the median, 2.3% at the 95th percentile and 7.0% at most (132 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.15       | 20  | 866.61   | 911.12   | 986.81   | 1011.69  | 1045.24  | 810.33   | 1054.56  | baseline                     | baseline |
| tsv                         | 18.30      | 258 | 54.63    | 54.89    | 55.31    | 55.50    | 55.91    | 54.12    | 55.99    | 15.8x                        | 15.9x    |
| tsv-wasm                    | 11.16      | 165 | 89.59    | 89.90    | 90.31    | 90.61    | 91.01    | 88.73    | 93.60    | 9.66x                        | 9.67x    |
| tsv+locations               | 12.98      | 192 | 77.02    | 77.47    | 77.87    | 78.07    | 78.71    | 76.24    | 78.88    | 11.2x                        | 11.3x    |
| tsv-wasm+locations          | 8.71       | 128 | 114.66   | 115.13   | 115.67   | 116.12   | 116.56   | 113.88   | 118.39   | 7.55x                        | 7.56x    |
| tsv-wasm-internal           | 24.40      | 340 | 40.97    | 41.10    | 41.27    | 41.47    | 41.69    | 40.77    | 42.25    | 21.1x                        | 21.2x    |
| rsvelte-parse               | 0.94       | 23  | 1063.72  | 1064.97  | 1066.82  | 1067.87  | 1069.95  | 1057.26  | 1070.53  | 0.81x                        | 0.81x    |
| rsvelte-parse-skip-expr-loc | 1.60       | 25  | 625.68   | 626.79   | 627.78   | 628.08   | 628.19   | 623.05   | 628.21   | 1.38x                        | 1.39x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 5.1 MB/s, tsv 80.2 MB/s, tsv-wasm 48.9 MB/s, tsv+locations 56.9 MB/s, tsv-wasm+locations 38.2 MB/s, tsv-wasm-internal 106.9 MB/s, rsvelte-parse 4.1 MB/s, rsvelte-parse-skip-expr-loc 7.0 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.2x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.08       | 24  | 12.68   | 12.82   | 12.86   | 12.90   | 12.92   | 12.46   | 12.92   | baseline              | baseline |
| tsv        | 13.35      | 189 | 0.07    | 0.08    | 0.08    | 0.08    | 0.08    | 0.07    | 0.08    | 169.6x                | 169.4x   |
| tsv-wasm   | 6.01       | 92  | 0.17    | 0.17    | 0.17    | 0.17    | 0.17    | 0.16    | 0.17    | 76.4x                 | 76.5x    |
| oxfmt      | 0.08       | 21  | 12.42   | 12.49   | 12.56   | 12.61   | 12.62   | 12.30   | 12.62   | 1.02x                 | 1.02x    |
| biome-wasm | 0.66       | 23  | 1.50    | 1.51    | 1.52    | 1.52    | 1.54    | 1.50    | 1.54    | 8.43x                 | 8.43x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.3 MB/s, tsv 58.4 MB/s, tsv-wasm 26.3 MB/s, oxfmt 0.4 MB/s, biome-wasm 2.9 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2313/2331 (99%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n  | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | -- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.46       | 24 | 2148.87  | 2173.27  | 2182.38  | 2184.47  | 2192.75  | 2131.95  | 2195.13  | baseline                      | baseline |
| tsv                | 3.94       | 60 | 253.71   | 254.15   | 254.96   | 255.50   | 255.71   | 251.87   | 255.76   | 8.50x                         | 8.47x    |
| tsv-wasm           | 2.55       | 38 | 392.18   | 393.46   | 394.38   | 394.84   | 396.09   | 390.67   | 396.68   | 5.50x                         | 5.48x    |
| tsv+locations      | 2.75       | 42 | 363.45   | 364.73   | 365.78   | 366.24   | 369.22   | 360.32   | 369.80   | 5.93x                         | 5.91x    |
| tsv-wasm+locations | 1.99       | 30 | 502.70   | 503.56   | 507.25   | 508.02   | 508.65   | 499.20   | 508.75   | 4.29x                         | 4.27x    |
| tsv-wasm-internal  | 4.87       | 75 | 204.61   | 207.50   | 208.09   | 208.34   | 208.60   | 203.33   | 208.65   | 10.5x                         | 10.5x    |
| oxc-parser         | 0.51       | 24 | 1973.71  | 1981.77  | 1987.30  | 1989.84  | 1992.84  | 1940.65  | 1993.61  | 1.09x                         | 1.09x    |
| oxc-parser-wasm    | 0.49       | 23 | 2053.86  | 2064.26  | 2067.59  | 2068.30  | 2069.38  | 2040.90  | 2069.69  | 1.05x                         | 1.05x    |
| oxc-parser-raw     | 4.30       | 66 | 232.30   | 233.15   | 233.66   | 233.98   | 234.44   | 230.09   | 234.96   | 9.29x                         | 9.25x    |
| yuku               | 3.81       | 56 | 263.36   | 265.87   | 267.94   | 269.04   | 271.02   | 255.51   | 271.65   | 8.21x                         | 8.16x    |
| yuku-wasm          | 3.20       | 46 | 312.41   | 315.03   | 316.27   | 317.23   | 319.73   | 309.82   | 321.46   | 6.90x                         | 6.88x    |
| swc                | 0.40       | 24 | 2487.64  | 2490.77  | 2494.35  | 2496.61  | 2498.90  | 2479.85  | 2499.47  | 0.87x                         | 0.86x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 12.5 MB/s, tsv 106.3 MB/s, tsv-wasm 68.8 MB/s, tsv+locations 74.2 MB/s, tsv-wasm+locations 53.7 MB/s, tsv-wasm-internal 131.3 MB/s, oxc-parser 13.7 MB/s, oxc-parser-wasm 13.1 MB/s, oxc-parser-raw 116.1 MB/s, yuku 102.7 MB/s, yuku-wasm 86.2 MB/s, swc 10.8 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), oxc-parser-raw 5700/5700 (100%), yuku 5700/5700 (100%), yuku-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 1.9x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.04       | 24 | 25.34   | 25.53   | 25.69   | 25.70   | 25.81   | 24.91   | 25.85   | baseline              | baseline |
| tsv         | 2.37       | 35 | 0.42    | 0.42    | 0.42    | 0.42    | 0.42    | 0.42    | 0.42    | 60.2x                 | 60.2x    |
| tsv-wasm    | 1.21       | 24 | 0.83    | 0.83    | 0.83    | 0.83    | 0.83    | 0.83    | 0.83    | 30.6x                 | 30.6x    |
| oxfmt       | 0.91       | 24 | 1.09    | 1.10    | 1.12    | 1.12    | 1.13    | 1.06    | 1.13    | 23.1x                 | 23.2x    |
| biome-wasm  | 0.21       | 23 | 4.68    | 4.70    | 4.72    | 4.72    | 4.72    | 4.61    | 4.72    | 5.42x                 | 5.41x    |
| dprint-wasm | 0.64       | 24 | 1.54    | 1.63    | 1.63    | 1.63    | 1.63    | 1.54    | 1.63    | 16.1x                 | 16.4x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.1 MB/s, tsv 64.1 MB/s, tsv-wasm 32.6 MB/s, oxfmt 24.7 MB/s, biome-wasm 5.8 MB/s, dprint-wasm 17.2 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 52.78      | 772  | 18.88    | 19.19    | 19.54    | 19.76    | 20.03    | 18.31    | 20.81    | baseline                     | baseline |
| tsv                | 144.12     | 1567 | 6.95     | 7.09     | 7.21     | 7.37     | 7.55     | 6.86     | 7.77     | 2.73x                        | 2.72x    |
| tsv-wasm           | 98.89      | 1113 | 10.11    | 10.26    | 10.39    | 10.53    | 10.78    | 10.04    | 11.03    | 1.87x                        | 1.87x    |
| tsv+locations      | 107.05     | 1599 | 9.34     | 9.45     | 9.54     | 9.59     | 9.81     | 9.09     | 10.39    | 2.03x                        | 2.02x    |
| tsv-wasm+locations | 80.21      | 1190 | 12.46    | 12.58    | 12.65    | 12.71    | 13.17    | 12.20    | 16.76    | 1.52x                        | 1.52x    |
| tsv-wasm-internal  | 156.42     | 2145 | 6.41     | 6.42     | 6.45     | 6.47     | 6.56     | 6.30     | 6.78     | 2.96x                        | 2.94x    |
| postcss            | 45.31      | 671  | 21.96    | 22.41    | 22.71    | 22.81    | 23.02    | 21.55    | 23.30    | 0.86x                        | 0.86x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 41.1 MB/s, tsv 112.1 MB/s, tsv-wasm 76.9 MB/s, tsv+locations 83.3 MB/s, tsv-wasm+locations 62.4 MB/s, tsv-wasm-internal 121.7 MB/s, postcss 35.2 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 1.6x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 0.90       | 23   | 1108.39  | 1117.34  | 1127.36  | 1134.74  | 1141.74  | 1080.76  | 1143.51  | baseline              | baseline |
| tsv        | 136.80     | 1843 | 7.31     | 7.36     | 7.42     | 7.45     | 7.62     | 7.23     | 9.60     | 151.7x                | 151.7x   |
| tsv-wasm   | 82.19      | 1050 | 12.20    | 12.25    | 12.38    | 12.42    | 12.62    | 12.02    | 13.29    | 91.2x                 | 90.9x    |
| oxfmt      | 38.04      | 564  | 26.39    | 26.69    | 26.98    | 27.25    | 28.22    | 24.51    | 29.02    | 42.2x                 | 42.0x    |
| biome-wasm | 7.21       | 102  | 138.48   | 141.35   | 142.12   | 142.40   | 142.87   | 134.27   | 143.11   | 8.00x                 | 8.00x    |
| malva-wasm | 28.96      | 409  | 34.55    | 34.69    | 34.93    | 35.07    | 35.39    | 34.12    | 36.42    | 32.1x                 | 32.1x    |

**Files (intersection):** 188

**Throughput:** prettier 0.7 MB/s, tsv 100.0 MB/s, tsv-wasm 60.1 MB/s, oxfmt 27.8 MB/s, biome-wasm 5.3 MB/s, malva-wasm 21.2 MB/s

**Coverage:** prettier 192/192 (100%), tsv 192/192 (100%), tsv-wasm 192/192 (100%), oxfmt 192/192 (100%), biome-wasm 189/192 (98%), malva-wasm 191/192 (99%)

**Omitted from every row's timed set:** 4 of 192 files, 6.0% of the group's bytes (2.1% of its files) — by row: biome-wasm 3 (1 tool_limit, 2 harvest_artifact); malva-wasm 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

_Note: every `Nx` is speedup form — values > 1 mean self is faster. File counts come from the per-group `Files (intersection):` / `Coverage:` lines and the Comparisons table row labels._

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

## Comparisons to tsv (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **169.6x** prettier, **166.0x** oxfmt |
| format typescript (5699f) | **60.2x** prettier, **2.60x** oxfmt |
| format css (188f) | **151.7x** prettier, **3.60x** oxfmt |
| parse svelte (2331f) | **15.8x** svelte/compiler, **19.5x** rsvelte-parse |
| parse typescript (5698f) | **8.50x** acorn-typescript, **7.77x** oxc-parser, **0.92x** oxc-parser-raw, **1.04x** yuku, **9.80x** swc |
| parse css (192f) | **2.73x** svelte/compiler, **3.18x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **76.4x** prettier, **9.06x** biome-wasm |
| format typescript (5699f) | **30.6x** prettier, **5.65x** biome-wasm, **1.90x** dprint-wasm |
| format css (188f) | **91.2x** prettier, **11.4x** biome-wasm, **2.84x** malva-wasm |
| parse svelte (2331f) | **9.66x** svelte/compiler |
| parse typescript (5698f) | **5.50x** acorn-typescript, **5.24x** oxc-parser-wasm, **0.80x** yuku-wasm |
| parse css (192f) | **1.87x** svelte/compiler, **2.18x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. oxc-parser-raw is the same native parse as oxc-parser and hands JS the identical tree (byte parity graded per file), but crosses the boundary as a shared buffer that a generated JS deserializer builds the objects from instead of a JSON string — oxc’s `rawTransfer` option. Deserialization is eager and complete before `parseSync` returns, so the row materializes the full tree like tsv’s default rows, by the same kind of transfer: tsv’s rows also cross as a binary buffer (the tape) written straight from the AST and built into objects by a generated decoder, as oxc’s does. Native only. yuku (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to exactly oxc-parser’s length, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.41x, wasm 1.28x | typescript: native 1.43x, wasm 1.28x | css: native 1.35x, wasm 1.23x

## Unstable Rows

2 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| parse/svelte/svelte/compiler | 6.3% | 7.6% | +7.3% | 7.0% | 20/24 |
| format/typescript/dprint-wasm | 2.8% | 2.8% | -0.2% | 6.1% | 24/24 |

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
