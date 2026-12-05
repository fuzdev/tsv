# tsv benchmark results

**Runtime:** bun

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · bun 1.4.5

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-12-05T18:34:55.307Z — tsv 0.9.0 (f08be8a8)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@e6e8f9111](https://github.com/fuzdev/corpora/tree/e6e8f911158039b162644eaee44f79b14e287749) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (N-API, under Node/Bun) measure the N-API addon's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.9.10, prettier-plugin-svelte@4.1.1, oxc-parser@0.161.0, @oxc-parser/binding-wasm32-wasi@0.142.0, oxfmt@0.81.0, yuku@0.30.0, @biomejs/wasm-bundler@2.6.10, @dprint/typescript@0.103.4, dprint-plugin-malva@0.16.1, dprint-plugin-markup@0.28.0, postcss@8.5.34, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.22

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.8% apart at the median, 2.6% at the 95th percentile and 4.4% at most (129 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.23       | 24  | 816.43   | 824.79   | 830.28   | 835.03   | 838.62   | 789.14   | 839.45   | baseline                     | baseline |
| tsv                         | 14.12      | 212 | 70.66    | 71.84    | 72.66    | 73.35    | 74.46    | 68.13    | 75.11    | 11.5x                        | 11.6x    |
| tsv-wasm                    | 9.00       | 134 | 110.97   | 112.15   | 113.17   | 113.60   | 115.29   | 108.63   | 116.34   | 7.34x                        | 7.36x    |
| tsv+locations               | 9.14       | 138 | 109.59   | 110.79   | 112.07   | 112.74   | 114.16   | 103.18   | 114.56   | 7.46x                        | 7.45x    |
| tsv-wasm+locations          | 6.70       | 102 | 148.98   | 150.79   | 152.05   | 152.93   | 154.32   | 144.45   | 155.16   | 5.47x                        | 5.48x    |
| tsv-wasm-internal           | 24.09      | 313 | 41.79    | 41.93    | 42.15    | 42.61    | 43.01    | 40.67    | 43.38    | 19.7x                        | 19.5x    |
| rsvelte-parse               | 1.26       | 24  | 793.43   | 794.35   | 799.32   | 800.33   | 803.76   | 786.11   | 804.75   | 1.03x                        | 1.03x    |
| rsvelte-parse-skip-expr-loc | 2.02       | 33  | 494.16   | 495.97   | 497.17   | 498.59   | 500.70   | 490.21   | 501.46   | 1.65x                        | 1.65x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 5.4 MB/s, tsv 61.9 MB/s, tsv-wasm 39.4 MB/s, tsv+locations 40.1 MB/s, tsv-wasm+locations 29.4 MB/s, tsv-wasm-internal 105.5 MB/s, rsvelte-parse 5.5 MB/s, rsvelte-parse-skip-expr-loc 8.9 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.7x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.11       | 21  | 9.08    | 9.20    | 9.36    | 9.43    | 9.49    | 8.90    | 9.50    | baseline              | baseline |
| tsv        | 11.91      | 172 | 0.08    | 0.08    | 0.08    | 0.09    | 0.09    | 0.08    | 0.09    | 108.4x                | 108.1x   |
| tsv-wasm   | 5.48       | 84  | 0.18    | 0.18    | 0.18    | 0.18    | 0.18    | 0.18    | 0.18    | 49.9x                 | 49.8x    |
| oxfmt      | 0.11       | 24  | 8.97    | 9.21    | 9.28    | 9.31    | 9.45    | 8.72    | 9.49    | 1.01x                 | 1.01x    |
| biome-wasm | 0.61       | 21  | 1.64    | 1.67    | 1.67    | 1.67    | 1.68    | 1.55    | 1.68    | 5.56x                 | 5.52x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.5 MB/s, tsv 52.1 MB/s, tsv-wasm 24.0 MB/s, oxfmt 0.5 MB/s, biome-wasm 2.7 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2313/2331 (99%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n  | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | -- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.52       | 23 | 1934.87  | 1962.81  | 1973.07  | 1977.21  | 1991.47  | 1864.78  | 1995.62  | baseline                      | baseline |
| tsv                | 3.16       | 48 | 316.91   | 318.46   | 319.36   | 320.35   | 320.66   | 309.09   | 320.81   | 6.12x                         | 6.11x    |
| tsv-wasm           | 2.18       | 33 | 459.28   | 460.65   | 461.62   | 462.21   | 463.31   | 453.72   | 463.77   | 4.21x                         | 4.21x    |
| tsv+locations      | 2.16       | 33 | 461.99   | 464.62   | 469.06   | 469.61   | 471.23   | 449.00   | 471.89   | 4.18x                         | 4.19x    |
| tsv-wasm+locations | 1.65       | 26 | 608.17   | 610.25   | 612.25   | 614.89   | 616.58   | 598.05   | 616.90   | 3.18x                         | 3.18x    |
| tsv-wasm-internal  | 4.86       | 75 | 205.77   | 206.74   | 207.63   | 207.82   | 208.17   | 203.83   | 208.49   | 9.39x                         | 9.40x    |
| oxc-parser         | 0.95       | 24 | 1053.65  | 1058.00  | 1064.05  | 1066.03  | 1067.66  | 1043.87  | 1068.06  | 1.83x                         | 1.84x    |
| oxc-parser-wasm    | 0.68       | 24 | 1481.76  | 1499.96  | 1532.21  | 1539.89  | 1548.98  | 1419.10  | 1551.64  | 1.31x                         | 1.31x    |
| yuku               | 3.27       | 51 | 306.04   | 308.35   | 309.84   | 311.78   | 312.71   | 296.22   | 312.99   | 6.33x                         | 6.32x    |
| yuku-wasm          | 2.84       | 45 | 351.12   | 355.59   | 357.01   | 358.22   | 359.14   | 346.77   | 359.63   | 5.49x                         | 5.51x    |
| swc                | 0.66       | 24 | 1522.88  | 1525.83  | 1529.68  | 1530.04  | 1532.48  | 1507.38  | 1533.20  | 1.27x                         | 1.27x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 14.0 MB/s, tsv 85.4 MB/s, tsv-wasm 58.8 MB/s, tsv+locations 58.4 MB/s, tsv-wasm+locations 44.4 MB/s, tsv-wasm-internal 131.0 MB/s, oxc-parser 25.6 MB/s, oxc-parser-wasm 18.3 MB/s, yuku 88.3 MB/s, yuku-wasm 76.6 MB/s, swc 17.7 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), yuku 5700/5700 (100%), yuku-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.2x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.05       | 23 | 21.37   | 21.59   | 21.69   | 21.75   | 22.00   | 20.80   | 22.07   | baseline              | baseline |
| tsv         | 2.13       | 33 | 0.47    | 0.47    | 0.47    | 0.47    | 0.47    | 0.47    | 0.47    | 45.3x                 | 45.4x    |
| tsv-wasm    | 1.09       | 22 | 0.92    | 0.92    | 0.92    | 0.92    | 0.92    | 0.91    | 0.92    | 23.2x                 | 23.3x    |
| oxfmt       | 0.91       | 24 | 1.09    | 1.10    | 1.11    | 1.11    | 1.11    | 1.08    | 1.12    | 19.5x                 | 19.5x    |
| biome-wasm  | 0.21       | 24 | 4.76    | 4.80    | 4.81    | 4.82    | 4.84    | 4.68    | 4.85    | 4.47x                 | 4.49x    |
| dprint-wasm | 0.67       | 19 | 1.50    | 1.51    | 1.52    | 1.52    | 1.52    | 1.49    | 1.52    | 14.2x                 | 14.2x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.3 MB/s, tsv 57.4 MB/s, tsv-wasm 29.4 MB/s, oxfmt 24.7 MB/s, biome-wasm 5.7 MB/s, dprint-wasm 18.0 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 26.52      | 398  | 37.52    | 38.45    | 39.19    | 39.71    | 40.42    | 35.87    | 41.88    | baseline                     | baseline |
| tsv                | 116.14     | 1728 | 8.50     | 8.86     | 9.10     | 9.19     | 9.42     | 8.07     | 10.16    | 4.38x                        | 4.41x    |
| tsv-wasm           | 89.21      | 1338 | 11.14    | 11.50    | 11.70    | 11.80    | 12.37    | 10.54    | 12.60    | 3.36x                        | 3.37x    |
| tsv+locations      | 78.12      | 1171 | 12.82    | 13.13    | 13.40    | 13.59    | 13.90    | 11.54    | 15.50    | 2.95x                        | 2.93x    |
| tsv-wasm+locations | 68.31      | 1023 | 14.57    | 14.93    | 15.29    | 15.57    | 16.05    | 13.81    | 16.53    | 2.58x                        | 2.57x    |
| tsv-wasm-internal  | 164.93     | 2141 | 6.08     | 6.12     | 6.15     | 6.18     | 6.33     | 5.96     | 6.71     | 6.22x                        | 6.17x    |
| postcss            | 36.65      | 551  | 27.26    | 27.97    | 28.48    | 28.78    | 29.30    | 24.82    | 30.80    | 1.38x                        | 1.38x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 20.6 MB/s, tsv 90.4 MB/s, tsv-wasm 69.4 MB/s, tsv+locations 60.8 MB/s, tsv-wasm+locations 53.1 MB/s, tsv-wasm-internal 128.3 MB/s, postcss 28.5 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 1.8x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 1.20       | 24   | 836.20   | 848.34   | 859.45   | 861.92   | 864.33   | 803.02   | 864.98   | baseline              | baseline |
| tsv        | 139.86     | 1769 | 7.13     | 7.28     | 7.39     | 7.43     | 7.70     | 7.03     | 9.54     | 116.9x                | 117.3x   |
| tsv-wasm   | 86.09      | 1118 | 11.62    | 11.68    | 11.90    | 12.00    | 12.28    | 11.48    | 12.75    | 71.9x                 | 71.9x    |
| oxfmt      | 31.77      | 469  | 31.50    | 31.96    | 32.48    | 32.79    | 33.57    | 29.71    | 34.20    | 26.5x                 | 26.5x    |
| biome-wasm | 7.32       | 102  | 136.05   | 141.77   | 144.27   | 145.62   | 145.99   | 128.69   | 146.14   | 6.12x                 | 6.15x    |
| malva-wasm | 12.16      | 171  | 82.38    | 83.12    | 83.41    | 83.97    | 84.25    | 80.36    | 84.68    | 10.2x                 | 10.2x    |

**Files (intersection):** 188

**Throughput:** prettier 0.9 MB/s, tsv 102.3 MB/s, tsv-wasm 63.0 MB/s, oxfmt 23.2 MB/s, biome-wasm 5.4 MB/s, malva-wasm 8.9 MB/s

**Coverage:** prettier 192/192 (100%), tsv 192/192 (100%), tsv-wasm 192/192 (100%), oxfmt 192/192 (100%), biome-wasm 189/192 (98%), malva-wasm 191/192 (99%)

**Omitted from every row's timed set:** 4 of 192 files, 6.0% of the group's bytes (2.1% of its files) — by row: biome-wasm 3 (1 tool_limit, 2 harvest_artifact); malva-wasm 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

_Note: every `Nx` is speedup form — values > 1 mean self is faster. File counts come from the per-group `Files (intersection):` / `Coverage:` lines and the Comparisons table row labels._

## Binary Sizes

| Binary | Size | of which JS | Gzipped | vs tsv | vs tsv (gz) |
| --- | ---: | ---: | ---: | ---: | ---: |
| tsv-format-wasm | 3.0 MB | 14.6 KB | 1.2 MB | 0.9x | 0.9x |
| tsv-parse-wasm | 1.3 MB | 194.7 KB | 473.9 KB | 0.4x | 0.4x |
| tsv-wasm | 3.5 MB | 203.8 KB | 1.3 MB | — | — |
| biome (wasm) | 65.8 MB | 12.8 KB | 18.1 MB | 18.8x | 14.0x |
| dprint (wasm) | 3.7 MB | 13.7 KB | 1.1 MB | 1.0x | 0.8x |
| oxc-parser (wasm) | 1.7 MB | 239.5 KB | 538.4 KB | 0.5x | 0.4x |
| yuku (wasm) | 1.8 MB | 208.2 KB | 452.9 KB | 0.5x | 0.3x |
| malva (wasm) | 1.5 MB | — | 383.9 KB | 0.4x | 0.3x |
| markup_fmt (wasm) | 2.0 MB | — | 568.1 KB | 0.6x | 0.4x |
| tsv (ffi) | 5.4 MB | — | 2.7 MB | 1.0x | 1.0x |
| tsv format (ffi) | 4.0 MB | — | 1.9 MB | 0.7x | 0.7x |
| tsv parse (ffi) | 2.1 MB | — | 932.5 KB | 0.4x | 0.3x |
| tsv (napi) | 5.7 MB | 192.8 KB | 2.8 MB | — | — |
| oxc-parser+oxfmt (napi) | 20.2 MB | 7.6 MB | 7.5 MB | 3.5x | 2.7x |
| oxc-parser (napi) | 2.8 MB | 25.7 KB | 1.2 MB | 0.5x | 0.4x |
| oxfmt (napi) | 17.3 MB | 7.5 MB | 6.3 MB | 3.0x | 2.3x |
| yuku (napi) | 2.0 MB | 208.6 KB | 689.7 KB | 0.3x | 0.3x |
| rsvelte-fmt (binary) | 9.5 MB | — | 3.8 MB | 1.7x | 1.4x |
| rsvelte compiler (napi) | 18.3 MB | 36.1 KB | 7.6 MB | 3.2x | 2.8x |
| swc (napi) | 10.8 MB | 18.5 KB | 10.4 MB | 1.9x | 3.8x |
| svelte + acorn-typescript parsers (js bundle) | 500.5 KB | — | 124.9 KB | 0.1x | 0.1x |
| prettier + svelte plugin (js bundle) | 2.2 MB | — | 567.4 KB | 0.6x | 0.4x |
| prettier + parsers (js bundle) | 2.2 MB | — | 567.5 KB | 0.6x | 0.4x |

_`vs tsv` divides native rows by `tsv (napi)` — the binding this runtime benchmarks (FFI under Deno, N-API under Node/Bun), so the same artifact reads a different ratio in the deno and node/bun reports — and wasm and js-bundle rows by `tsv-wasm`, the portable artifact a JS bundle stands beside. Of tsv's native rows, `tsv (ffi)` and `tsv (napi)` are the profile-guided build the native rows time; `tsv format (ffi)` and `tsv parse (ffi)` are plain builds, sized only. Each size is the whole set a consumer loads: the binary plus a minified bundle of the JS entry beside it (`of which JS`; entries in `benches/js/size_bundles/js_*.ts`), and `vs tsv` compares those totals. Gzipped ≈ the artifact’s wire size (`gzip -c`, system default level; the `tsv (napi)` platform package also ships the `tsv` CLI binary, so its tarball is larger than this row). `vs tsv (gz)` compares gzipped bytes; `vs tsv` compares raw on-disk bytes. The `js bundle` rows are SYNTHESIZED, not shipped: the canonical tools publish no single artifact, so each is a minified, tree-shaken bundle of the minimum one capability needs (`benches/js/size_bundles/`), built by `deno bundle` during this run._

## Comparisons to tsv (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **108.4x** prettier, **107.6x** oxfmt |
| format typescript (5699f) | **45.3x** prettier, **2.33x** oxfmt |
| format css (188f) | **116.9x** prettier, **4.40x** oxfmt |
| parse svelte (2331f) | **11.5x** svelte/compiler, **11.2x** rsvelte-parse |
| parse typescript (5698f) | **6.12x** acorn-typescript, **3.33x** oxc-parser, **0.97x** yuku, **4.81x** swc |
| parse css (192f) | **4.38x** svelte/compiler, **3.17x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **49.9x** prettier, **8.97x** biome-wasm |
| format typescript (5699f) | **23.2x** prettier, **5.19x** biome-wasm, **1.64x** dprint-wasm |
| format css (188f) | **71.9x** prettier, **11.8x** biome-wasm, **7.08x** malva-wasm |
| parse svelte (2331f) | **7.34x** svelte/compiler |
| parse typescript (5698f) | **4.21x** acorn-typescript, **3.22x** oxc-parser-wasm, **0.77x** yuku-wasm |
| parse css (192f) | **3.36x** svelte/compiler, **2.43x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. yuku (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to exactly oxc-parser’s length, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.54x, wasm 1.34x | typescript: native 1.46x, wasm 1.33x | css: native 1.49x, wasm 1.31x

## Unstable Rows

1 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| parse/typescript/oxc-parser-wasm | 2.6% | 2.6% | +5.5% | 1.8% | 24/24 |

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
