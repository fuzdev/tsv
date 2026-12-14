# tsv benchmark results

**Runtime:** bun

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · bun 1.4.5

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-12-14T14:21:19.280Z — tsv 0.12.0 (5d661fb7)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@6400a41c7](https://github.com/fuzdev/corpora/tree/6400a41c71973f5fef0056e417c3390a20f9a5f6) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (N-API, under Node/Bun) measure the N-API addon's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.10.2, prettier-plugin-svelte@4.2.0, oxc-parser@0.162.0, oxfmt@0.82.0, yuku@0.30.2, @biomejs/wasm-bundler@2.6.11, @dprint/typescript@0.104.2, dprint-plugin-malva@0.16.2, dprint-plugin-markup@0.28.0, postcss@8.5.35, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.30

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.6% apart at the median, 2.3% at the 95th percentile and 4.3% at most (126 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.23       | 24  | 808.31   | 824.98   | 838.89   | 842.25   | 843.05   | 782.61   | 843.16   | baseline                     | baseline |
| tsv                         | 15.08      | 228 | 66.24    | 67.44    | 68.21    | 68.66    | 69.19    | 63.37    | 69.49    | 12.2x                        | 12.2x    |
| tsv-wasm                    | 9.92       | 151 | 100.70   | 101.99   | 103.04   | 103.79   | 104.85   | 96.99    | 105.28   | 8.05x                        | 8.03x    |
| tsv+locations               | 9.80       | 147 | 101.96   | 103.33   | 104.45   | 105.18   | 106.24   | 98.58    | 107.96   | 7.96x                        | 7.93x    |
| tsv-wasm+locations          | 7.15       | 109 | 139.92   | 141.22   | 143.32   | 144.19   | 145.89   | 134.71   | 146.29   | 5.80x                        | 5.78x    |
| tsv-wasm-internal           | 24.98      | 333 | 40.05    | 40.17    | 40.39    | 40.81    | 41.27    | 39.78    | 41.44    | 20.3x                        | 20.2x    |
| rsvelte-parse               | 1.26       | 23  | 794.07   | 797.75   | 798.76   | 799.38   | 799.69   | 789.56   | 799.74   | 1.02x                        | 1.02x    |
| rsvelte-parse-skip-expr-loc | 2.02       | 33  | 494.48   | 495.53   | 497.22   | 497.59   | 498.01   | 489.33   | 498.09   | 1.64x                        | 1.63x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 5.4 MB/s, tsv 66.1 MB/s, tsv-wasm 43.4 MB/s, tsv+locations 42.9 MB/s, tsv-wasm+locations 31.3 MB/s, tsv-wasm-internal 109.4 MB/s, rsvelte-parse 5.5 MB/s, rsvelte-parse-skip-expr-loc 8.9 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.5x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.11       | 24  | 9.21    | 9.27    | 9.42    | 9.47    | 9.50    | 8.93    | 9.51    | baseline              | baseline |
| tsv        | 13.34      | 186 | 0.07    | 0.08    | 0.08    | 0.08    | 0.08    | 0.07    | 0.08    | 122.7x                | 122.9x   |
| tsv-wasm   | 5.95       | 89  | 0.17    | 0.17    | 0.17    | 0.17    | 0.17    | 0.17    | 0.17    | 54.7x                 | 54.8x    |
| oxfmt      | 0.11       | 24  | 9.17    | 9.30    | 9.33    | 9.36    | 9.39    | 8.85    | 9.39    | 1.01x                 | 1.00x    |
| biome-wasm | 0.61       | 21  | 1.65    | 1.66    | 1.67    | 1.68    | 1.68    | 1.54    | 1.69    | 5.63x                 | 5.59x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.5 MB/s, tsv 58.4 MB/s, tsv-wasm 26.0 MB/s, oxfmt 0.5 MB/s, biome-wasm 2.7 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2313/2331 (99%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n  | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | -- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.51       | 23 | 1966.18  | 1982.68  | 2000.88  | 2004.74  | 2033.59  | 1917.81  | 2042.06  | baseline                      | baseline |
| tsv                | 3.45       | 54 | 289.87   | 291.22   | 293.12   | 294.04   | 297.17   | 284.93   | 297.60   | 6.78x                         | 6.78x    |
| tsv-wasm           | 2.39       | 37 | 418.51   | 420.88   | 423.74   | 424.14   | 424.39   | 412.22   | 424.51   | 4.70x                         | 4.70x    |
| tsv+locations      | 2.31       | 35 | 432.67   | 434.79   | 437.71   | 440.15   | 441.28   | 426.10   | 441.82   | 4.54x                         | 4.54x    |
| tsv-wasm+locations | 1.77       | 27 | 564.47   | 565.52   | 567.24   | 567.84   | 569.79   | 560.11   | 570.41   | 3.48x                         | 3.48x    |
| tsv-wasm-internal  | 5.06       | 76 | 196.88   | 200.04   | 200.89   | 201.18   | 202.08   | 194.02   | 202.50   | 9.95x                         | 9.99x    |
| oxc-parser         | 0.93       | 24 | 1084.39  | 1090.94  | 1095.97  | 1098.47  | 1099.61  | 1058.65  | 1099.87  | 1.82x                         | 1.81x    |
| yuku               | 3.28       | 51 | 305.35   | 307.20   | 308.88   | 309.55   | 310.72   | 299.76   | 311.31   | 6.44x                         | 6.44x    |
| yuku-wasm          | 2.88       | 45 | 347.02   | 348.79   | 351.49   | 354.19   | 355.72   | 342.42   | 355.82   | 5.66x                         | 5.67x    |
| swc                | 0.62       | 24 | 1607.33  | 1610.91  | 1613.18  | 1613.45  | 1613.51  | 1594.56  | 1613.52  | 1.22x                         | 1.22x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 13.7 MB/s, tsv 93.1 MB/s, tsv-wasm 64.5 MB/s, tsv+locations 62.3 MB/s, tsv-wasm+locations 47.8 MB/s, tsv-wasm-internal 136.6 MB/s, oxc-parser 25.0 MB/s, yuku 88.4 MB/s, yuku-wasm 77.6 MB/s, swc 16.8 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), yuku 5700/5700 (100%), yuku-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.1x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.05       | 24 | 20.58   | 20.91   | 20.95   | 20.97   | 20.98   | 20.14   | 20.98   | baseline              | baseline |
| tsv         | 2.41       | 39 | 0.41    | 0.42    | 0.42    | 0.42    | 0.42    | 0.41    | 0.42    | 49.7x                 | 49.7x    |
| tsv-wasm    | 1.18       | 23 | 0.84    | 0.87    | 0.88    | 0.88    | 0.88    | 0.84    | 0.88    | 24.2x                 | 24.5x    |
| oxfmt       | 0.94       | 24 | 1.06    | 1.07    | 1.07    | 1.08    | 1.08    | 1.05    | 1.08    | 19.4x                 | 19.4x    |
| biome-wasm  | 0.21       | 23 | 4.73    | 4.75    | 4.77    | 4.78    | 4.79    | 4.67    | 4.79    | 4.36x                 | 4.35x    |
| dprint-wasm | 0.67       | 18 | 1.49    | 1.50    | 1.50    | 1.51    | 1.51    | 1.48    | 1.51    | 13.8x                 | 13.8x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.3 MB/s, tsv 65.1 MB/s, tsv-wasm 31.7 MB/s, oxfmt 25.4 MB/s, biome-wasm 5.7 MB/s, dprint-wasm 18.1 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 26.82      | 405  | 37.12    | 38.05    | 38.87    | 39.36    | 40.04    | 34.77    | 40.70    | baseline                     | baseline |
| tsv                | 125.82     | 1873 | 7.84     | 8.20     | 8.45     | 8.54     | 8.73     | 7.27     | 9.01     | 4.69x                        | 4.73x    |
| tsv-wasm           | 96.65      | 1443 | 10.32    | 10.60    | 10.76    | 10.88    | 11.44    | 9.70     | 12.14    | 3.60x                        | 3.60x    |
| tsv+locations      | 83.00      | 1243 | 12.05    | 12.36    | 12.65    | 12.82    | 13.21    | 10.83    | 14.77    | 3.09x                        | 3.08x    |
| tsv-wasm+locations | 72.01      | 1060 | 13.82    | 14.13    | 14.50    | 14.69    | 14.95    | 13.05    | 15.33    | 2.68x                        | 2.69x    |
| tsv-wasm-internal  | 168.10     | 2125 | 5.96     | 5.99     | 6.02     | 6.05     | 6.15     | 5.88     | 6.27     | 6.27x                        | 6.23x    |
| postcss            | 36.87      | 555  | 27.10    | 27.73    | 28.40    | 28.76    | 29.35    | 25.09    | 29.98    | 1.37x                        | 1.37x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 20.9 MB/s, tsv 97.9 MB/s, tsv-wasm 75.2 MB/s, tsv+locations 64.6 MB/s, tsv-wasm+locations 56.0 MB/s, tsv-wasm-internal 130.8 MB/s, postcss 28.7 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 1.7x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 1.17       | 23   | 849.77   | 860.91   | 865.34   | 866.99   | 869.13   | 832.00   | 869.70   | baseline              | baseline |
| tsv        | 142.76     | 1535 | 7.01     | 7.20     | 7.29     | 7.32     | 7.56     | 6.95     | 11.53    | 121.5x                | 121.2x   |
| tsv-wasm   | 85.99      | 1145 | 11.63    | 11.69    | 11.88    | 11.99    | 12.26    | 11.49    | 15.97    | 73.2x                 | 73.1x    |
| oxfmt      | 32.14      | 476  | 31.07    | 31.50    | 32.06    | 32.47    | 33.19    | 29.37    | 33.85    | 27.4x                 | 27.4x    |
| biome-wasm | 7.31       | 102  | 136.35   | 142.20   | 143.71   | 144.05   | 144.73   | 128.94   | 146.24   | 6.23x                 | 6.23x    |
| malva-wasm | 28.52      | 400  | 34.98    | 35.34    | 35.77    | 35.89    | 36.58    | 34.54    | 36.97    | 24.3x                 | 24.3x    |

**Files (intersection):** 188

**Throughput:** prettier 0.9 MB/s, tsv 104.4 MB/s, tsv-wasm 62.9 MB/s, oxfmt 23.5 MB/s, biome-wasm 5.3 MB/s, malva-wasm 20.9 MB/s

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
| format svelte (2329f) | **122.7x** prettier, **121.8x** oxfmt |
| format typescript (5699f) | **49.7x** prettier, **2.56x** oxfmt |
| format css (188f) | **121.5x** prettier, **4.44x** oxfmt |
| parse svelte (2331f) | **12.2x** svelte/compiler, **12.0x** rsvelte-parse |
| parse typescript (5698f) | **6.78x** acorn-typescript, **3.73x** oxc-parser, **1.05x** yuku, **5.54x** swc |
| parse css (192f) | **4.69x** svelte/compiler, **3.41x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **54.7x** prettier, **9.72x** biome-wasm |
| format typescript (5699f) | **24.2x** prettier, **5.56x** biome-wasm, **1.75x** dprint-wasm |
| format css (188f) | **73.2x** prettier, **11.8x** biome-wasm, **3.02x** malva-wasm |
| parse svelte (2331f) | **8.05x** svelte/compiler |
| parse typescript (5698f) | **4.70x** acorn-typescript, **0.83x** yuku-wasm |
| parse css (192f) | **3.60x** svelte/compiler, **2.62x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. yuku (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to exactly oxc-parser’s length, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.54x, wasm 1.39x | typescript: native 1.49x, wasm 1.35x | css: native 1.52x, wasm 1.34x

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
