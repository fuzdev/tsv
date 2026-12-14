# tsv benchmark results

**Runtime:** node

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · node 26.13.0

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-12-14T13:26:34.110Z — tsv 0.12.0 (5d661fb7)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@6400a41c7](https://github.com/fuzdev/corpora/tree/6400a41c71973f5fef0056e417c3390a20f9a5f6) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (N-API, under Node/Bun) measure the N-API addon's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.10.2, prettier-plugin-svelte@4.2.0, oxc-parser@0.162.0, oxfmt@0.82.0, yuku@0.30.2, @biomejs/wasm-bundler@2.6.11, @dprint/typescript@0.104.2, dprint-plugin-malva@0.16.2, dprint-plugin-markup@0.28.0, postcss@8.5.35, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.30

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.5% apart at the median, 1.9% at the 95th percentile and 5.7% at most (132 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.30       | 23  | 769.37   | 776.45   | 780.98   | 783.08   | 785.27   | 753.70   | 785.88   | baseline                     | baseline |
| tsv                         | 17.35      | 253 | 57.59    | 57.92    | 58.38    | 58.63    | 66.82    | 56.72    | 72.70    | 13.4x                        | 13.4x    |
| tsv-wasm                    | 11.21      | 163 | 89.13    | 89.58    | 90.16    | 90.46    | 90.82    | 88.26    | 91.13    | 8.64x                        | 8.63x    |
| tsv+locations               | 12.43      | 187 | 80.44    | 81.04    | 81.52    | 81.84    | 82.67    | 78.95    | 84.22    | 9.58x                        | 9.56x    |
| tsv-wasm+locations          | 8.72       | 127 | 114.08   | 116.25   | 116.74   | 117.32   | 118.08   | 113.05   | 118.72   | 6.71x                        | 6.74x    |
| tsv-wasm-internal           | 24.44      | 330 | 40.93    | 41.08    | 41.31    | 41.64    | 42.09    | 40.60    | 42.19    | 18.8x                        | 18.8x    |
| rsvelte-parse               | 0.94       | 23  | 1060.98  | 1063.18  | 1064.72  | 1066.55  | 1067.12  | 1056.31  | 1067.19  | 0.73x                        | 0.73x    |
| rsvelte-parse-skip-expr-loc | 1.61       | 25  | 620.17   | 621.65   | 623.30   | 623.43   | 623.75   | 618.54   | 623.85   | 1.24x                        | 1.24x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 5.7 MB/s, tsv 76.0 MB/s, tsv-wasm 49.1 MB/s, tsv+locations 54.5 MB/s, tsv-wasm+locations 38.2 MB/s, tsv-wasm-internal 107.1 MB/s, rsvelte-parse 4.1 MB/s, rsvelte-parse-skip-expr-loc 7.1 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.2x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.09       | 24  | 11.24   | 11.29   | 11.33   | 11.35   | 11.37   | 10.97   | 11.37   | baseline              | baseline |
| tsv        | 13.31      | 200 | 0.08    | 0.08    | 0.08    | 0.08    | 0.08    | 0.07    | 0.08    | 149.4x                | 149.8x   |
| tsv-wasm   | 6.07       | 93  | 0.16    | 0.17    | 0.17    | 0.17    | 0.17    | 0.16    | 0.17    | 68.1x                 | 68.2x    |
| oxfmt      | 0.09       | 24  | 10.89   | 10.94   | 10.95   | 10.97   | 11.00   | 10.75   | 11.00   | 1.03x                 | 1.03x    |
| biome-wasm | 0.66       | 24  | 1.51    | 1.52    | 1.53    | 1.53    | 1.53    | 1.50    | 1.53    | 7.41x                 | 7.43x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.4 MB/s, tsv 58.3 MB/s, tsv-wasm 26.5 MB/s, oxfmt 0.4 MB/s, biome-wasm 2.9 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2313/2331 (99%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n  | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | -- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.46       | 24 | 2176.12  | 2186.90  | 2194.09  | 2197.48  | 2198.76  | 2158.61  | 2198.99  | baseline                      | baseline |
| tsv                | 3.77       | 56 | 265.27   | 266.56   | 267.11   | 267.42   | 267.81   | 262.22   | 268.22   | 8.21x                         | 8.20x    |
| tsv-wasm           | 2.54       | 37 | 393.01   | 395.28   | 396.01   | 396.78   | 397.51   | 389.39   | 397.56   | 5.53x                         | 5.54x    |
| tsv+locations      | 2.68       | 40 | 373.20   | 374.94   | 375.55   | 376.06   | 377.03   | 368.53   | 377.51   | 5.83x                         | 5.83x    |
| tsv-wasm+locations | 1.98       | 30 | 505.55   | 506.48   | 508.62   | 508.99   | 509.30   | 501.85   | 509.38   | 4.31x                         | 4.30x    |
| tsv-wasm-internal  | 4.88       | 74 | 204.85   | 206.20   | 206.79   | 207.02   | 207.60   | 202.80   | 208.06   | 10.6x                         | 10.6x    |
| oxc-parser         | 0.51       | 21 | 1950.21  | 1955.58  | 1961.96  | 1965.20  | 1983.36  | 1933.15  | 1988.70  | 1.12x                         | 1.12x    |
| oxc-parser-wasm    | 0.49       | 24 | 2027.67  | 2039.99  | 2049.39  | 2050.35  | 2051.40  | 1999.79  | 2051.69  | 1.07x                         | 1.07x    |
| oxc-parser-raw     | 2.31       | 26 | 433.11   | 459.76   | 462.13   | 463.84   | 469.52   | 429.06   | 472.18   | 5.04x                         | 5.02x    |
| yuku               | 3.86       | 60 | 258.59   | 260.68   | 262.80   | 263.23   | 264.84   | 254.91   | 265.72   | 8.40x                         | 8.42x    |
| yuku-wasm          | 3.21       | 50 | 311.84   | 312.56   | 313.01   | 313.37   | 313.56   | 309.99   | 313.67   | 6.98x                         | 6.98x    |
| swc                | 0.40       | 24 | 2479.26  | 2501.00  | 2503.65  | 2508.64  | 2510.96  | 2454.23  | 2511.40  | 0.88x                         | 0.88x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 12.4 MB/s, tsv 101.8 MB/s, tsv-wasm 68.6 MB/s, tsv+locations 72.3 MB/s, tsv-wasm+locations 53.4 MB/s, tsv-wasm-internal 131.7 MB/s, oxc-parser 13.8 MB/s, oxc-parser-wasm 13.3 MB/s, oxc-parser-raw 62.4 MB/s, yuku 104.1 MB/s, yuku-wasm 86.5 MB/s, swc 10.9 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), oxc-parser-raw 5700/5700 (100%), yuku 5700/5700 (100%), yuku-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 1.9x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.05       | 24 | 22.11   | 22.19   | 22.25   | 22.27   | 22.27   | 21.97   | 22.27   | baseline              | baseline |
| tsv         | 2.41       | 39 | 0.42    | 0.42    | 0.42    | 0.42    | 0.42    | 0.41    | 0.42    | 53.3x                 | 53.2x    |
| tsv-wasm    | 1.21       | 23 | 0.82    | 0.83    | 0.83    | 0.83    | 0.83    | 0.82    | 0.83    | 26.9x                 | 26.9x    |
| oxfmt       | 0.92       | 23 | 1.10    | 1.10    | 1.11    | 1.11    | 1.12    | 1.05    | 1.12    | 20.3x                 | 20.1x    |
| biome-wasm  | 0.21       | 24 | 4.70    | 4.71    | 4.71    | 4.72    | 4.73    | 4.68    | 4.73    | 4.71x                 | 4.71x    |
| dprint-wasm | 0.62       | 22 | 1.63    | 1.63    | 1.63    | 1.64    | 1.64    | 1.54    | 1.64    | 13.8x                 | 13.6x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.2 MB/s, tsv 65.0 MB/s, tsv-wasm 32.8 MB/s, oxfmt 24.7 MB/s, biome-wasm 5.7 MB/s, dprint-wasm 16.9 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 52.67      | 772  | 18.90    | 19.20    | 19.61    | 19.84    | 20.26    | 18.33    | 22.19    | baseline                     | baseline |
| tsv                | 138.98     | 1663 | 7.18     | 7.40     | 7.64     | 7.77     | 7.98     | 7.07     | 8.37     | 2.64x                        | 2.63x    |
| tsv-wasm           | 98.59      | 1307 | 10.16    | 10.26    | 10.39    | 10.53    | 10.87    | 9.95     | 11.45    | 1.87x                        | 1.86x    |
| tsv+locations      | 105.21     | 1567 | 9.50     | 9.63     | 9.73     | 9.77     | 10.08    | 9.21     | 13.85    | 2.00x                        | 1.99x    |
| tsv-wasm+locations | 80.15      | 1188 | 12.47    | 12.58    | 12.66    | 12.73    | 13.11    | 12.22    | 13.83    | 1.52x                        | 1.52x    |
| tsv-wasm-internal  | 155.43     | 2190 | 6.44     | 6.47     | 6.49     | 6.52     | 6.62     | 6.35     | 10.75    | 2.95x                        | 2.93x    |
| postcss            | 45.10      | 667  | 22.06    | 22.53    | 22.80    | 22.90    | 23.06    | 21.68    | 23.19    | 0.86x                        | 0.86x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 41.0 MB/s, tsv 108.1 MB/s, tsv-wasm 76.7 MB/s, tsv+locations 81.8 MB/s, tsv-wasm+locations 62.4 MB/s, tsv-wasm-internal 120.9 MB/s, postcss 35.1 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 1.6x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 0.97       | 24   | 1041.41  | 1047.66  | 1051.96  | 1053.52  | 1055.64  | 1001.17  | 1056.21  | baseline              | baseline |
| tsv        | 137.37     | 1798 | 7.27     | 7.34     | 7.38     | 7.42     | 7.57     | 7.22     | 11.26    | 141.7x                | 143.2x   |
| tsv-wasm   | 82.91      | 1049 | 12.06    | 12.15    | 12.22    | 12.28    | 12.48    | 11.96    | 13.21    | 85.5x                 | 86.4x    |
| oxfmt      | 31.43      | 470  | 31.82    | 32.31    | 32.73    | 33.04    | 34.10    | 30.19    | 35.07    | 32.4x                 | 32.7x    |
| biome-wasm | 7.17       | 102  | 139.43   | 142.12   | 143.14   | 143.48   | 144.74   | 135.37   | 144.76   | 7.40x                 | 7.47x    |
| malva-wasm | 29.02      | 411  | 34.42    | 34.61    | 34.85    | 34.99    | 35.31    | 34.18    | 35.53    | 29.9x                 | 30.3x    |

**Files (intersection):** 188

**Throughput:** prettier 0.7 MB/s, tsv 100.5 MB/s, tsv-wasm 60.6 MB/s, oxfmt 23.0 MB/s, biome-wasm 5.2 MB/s, malva-wasm 21.2 MB/s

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
| tsv (ffi) | 5.4 MB | — | 2.7 MB | 1.0x | 1.0x |
| tsv format (ffi) | 4.0 MB | — | 1.9 MB | 0.7x | 0.7x |
| tsv parse (ffi) | 2.1 MB | — | 943.3 KB | 0.4x | 0.3x |
| tsv (napi) | 5.7 MB | 193.0 KB | 2.8 MB | — | — |
| oxc-parser+oxfmt (napi) | 20.2 MB | 7.6 MB | 7.5 MB | 3.6x | 2.7x |
| oxc-parser (napi) | 2.8 MB | 25.7 KB | 1.2 MB | 0.5x | 0.4x |
| oxfmt (napi) | 17.4 MB | 7.5 MB | 6.3 MB | 3.1x | 2.3x |
| yuku (napi) | 2.0 MB | 208.6 KB | 689.9 KB | 0.3x | 0.2x |
| rsvelte-fmt (binary) | 9.5 MB | — | 3.8 MB | 1.7x | 1.4x |
| rsvelte compiler (napi) | 18.3 MB | 36.1 KB | 7.6 MB | 3.2x | 2.8x |
| swc (napi) | 9.7 MB | 16.9 KB | 9.3 MB | 1.7x | 3.4x |
| svelte + acorn-typescript parsers (js bundle) | 500.5 KB | — | 124.9 KB | 0.1x | 0.1x |
| prettier + svelte plugin (js bundle) | 2.2 MB | — | 571.5 KB | 0.6x | 0.4x |
| prettier + parsers (js bundle) | 2.2 MB | — | 571.8 KB | 0.6x | 0.4x |

_`vs tsv` divides native rows by `tsv (napi)` — the binding this runtime benchmarks (FFI under Deno, N-API under Node/Bun), so the same artifact reads a different ratio in the deno and node/bun reports — and wasm and js-bundle rows by `tsv-wasm`, the portable artifact a JS bundle stands beside. Of tsv's native rows, `tsv (ffi)` and `tsv (napi)` are the profile-guided build the native rows time; `tsv format (ffi)` and `tsv parse (ffi)` are plain builds, sized only. Each size is the whole set a consumer loads: the binary plus a minified bundle of the JS entry beside it (`of which JS`; entries in `benches/js/size_bundles/js_*.ts`), and `vs tsv` compares those totals. Gzipped ≈ the artifact’s wire size (`gzip -c`, system default level; the `tsv (napi)` platform package also ships the `tsv` CLI binary, so its tarball is larger than this row). `vs tsv (gz)` compares gzipped bytes; `vs tsv` compares raw on-disk bytes. The `js bundle` rows are SYNTHESIZED, not shipped: the canonical tools publish no single artifact, so each is a minified, tree-shaken bundle of the minimum one capability needs (`benches/js/size_bundles/`), built by `deno bundle` during this run._

## Comparisons to tsv (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **149.4x** prettier, **144.9x** oxfmt |
| format typescript (5699f) | **53.3x** prettier, **2.63x** oxfmt |
| format css (188f) | **141.7x** prettier, **4.37x** oxfmt |
| parse svelte (2331f) | **13.4x** svelte/compiler, **18.4x** rsvelte-parse |
| parse typescript (5698f) | **8.21x** acorn-typescript, **7.35x** oxc-parser, **1.63x** oxc-parser-raw, **0.98x** yuku, **9.37x** swc |
| parse css (192f) | **2.64x** svelte/compiler, **3.08x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **68.1x** prettier, **9.18x** biome-wasm |
| format typescript (5699f) | **26.9x** prettier, **5.70x** biome-wasm, **1.94x** dprint-wasm |
| format css (188f) | **85.5x** prettier, **11.6x** biome-wasm, **2.86x** malva-wasm |
| parse svelte (2331f) | **8.64x** svelte/compiler |
| parse typescript (5698f) | **5.53x** acorn-typescript, **5.16x** oxc-parser-wasm, **0.79x** yuku-wasm |
| parse css (192f) | **1.87x** svelte/compiler, **2.19x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. oxc-parser-raw is the same native parse as oxc-parser and hands JS the identical tree (byte parity graded per file), but crosses the boundary as a shared buffer that a generated JS deserializer builds the objects from instead of a JSON string — oxc’s undocumented `experimentalRawTransfer`. Deserialization is eager and complete before `parseSync` returns, so the row materializes the full tree like tsv’s default rows, by the same kind of transfer: tsv’s rows also cross as a binary buffer (the tape) written straight from the AST and built into objects by a generated decoder, as oxc’s does. Native only, and absent under Bun, where oxc does not support raw transfer. yuku (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to exactly oxc-parser’s length, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.40x, wasm 1.29x | typescript: native 1.41x, wasm 1.28x | css: native 1.32x, wasm 1.23x

## Unstable Rows

1 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| format/typescript/dprint-wasm | 2.7% | 2.6% | -0.4% | 5.7% | 22/24 |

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
