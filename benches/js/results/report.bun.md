# tsv benchmark results

**Runtime:** bun

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · bun 1.4.4

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-11-29T05:59:42.973Z — tsv 0.8.1 (3d0f2beb)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@ee37bdf96](https://github.com/fuzdev/corpora/tree/ee37bdf967161ad4a12527e3dc58ba95209ee13f) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (N-API, under Node/Bun) measure the N-API addon's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.9.10, prettier-plugin-svelte@4.1.1, oxc-parser@0.156.0, @oxc-parser/binding-wasm32-wasi@0.142.0, oxfmt@0.75.0, yuku-parser@0.19.0, @biomejs/wasm-bundler@2.6.4, @dprint/typescript@0.96.1, dprint-plugin-malva@0.16.0, dprint-plugin-markup@0.27.6, postcss@8.5.32, @rsvelte/fmt@0.7.25, @rsvelte/vite-plugin-svelte-native@0.3.17 (targets svelte@5.57.1), @swc/core@1.16.21

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.6% apart at the median, 2.1% at the 95th percentile and 3.5% at most (138 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.22       | 24  | 821.46   | 829.89   | 834.95   | 837.12   | 847.60   | 793.38   | 850.64   | baseline                     | baseline |
| tsv                         | 14.15      | 213 | 70.70    | 71.73    | 72.43    | 72.71    | 73.66    | 68.20    | 74.01    | 11.6x                        | 11.6x    |
| tsv-wasm                    | 9.05       | 135 | 110.33   | 111.30   | 112.80   | 113.44   | 114.39   | 107.74   | 115.04   | 7.41x                        | 7.45x    |
| tsv+locations               | 9.11       | 139 | 109.83   | 111.32   | 112.57   | 113.40   | 113.87   | 103.94   | 114.11   | 7.46x                        | 7.48x    |
| tsv-wasm+locations          | 6.65       | 102 | 150.06   | 152.40   | 153.40   | 154.01   | 156.07   | 145.41   | 156.98   | 5.44x                        | 5.47x    |
| tsv-internal                | 47.33      | 621 | 21.13    | 21.26    | 21.54    | 21.73    | 21.99    | 20.78    | 25.03    | 38.8x                        | 38.9x    |
| tsv-wasm-internal           | 23.92      | 310 | 41.83    | 41.95    | 42.26    | 42.50    | 42.86    | 41.45    | 43.14    | 19.6x                        | 19.6x    |
| rsvelte-parse               | 1.23       | 23  | 815.08   | 819.96   | 822.13   | 825.22   | 826.45   | 808.74   | 826.69   | 1.00x                        | 1.01x    |
| rsvelte-parse-skip-expr-loc | 2.00       | 31  | 499.50   | 501.22   | 503.42   | 504.34   | 506.15   | 496.14   | 506.64   | 1.64x                        | 1.64x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 5.3 MB/s, tsv 62.0 MB/s, tsv-wasm 39.6 MB/s, tsv+locations 39.9 MB/s, tsv-wasm+locations 29.1 MB/s, tsv-internal 207.4 MB/s, tsv-wasm-internal 104.8 MB/s, rsvelte-parse 5.4 MB/s, rsvelte-parse-skip-expr-loc 8.8 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 3.3x tsv-internal, tsv-wasm 2.6x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.11       | 24  | 9.24    | 9.34    | 9.44    | 9.49    | 9.52    | 9.06    | 9.53    | baseline              | baseline |
| tsv        | 11.95      | 169 | 0.08    | 0.08    | 0.08    | 0.08    | 0.09    | 0.08    | 0.09    | 110.8x                | 110.3x   |
| tsv-wasm   | 5.39       | 79  | 0.19    | 0.19    | 0.19    | 0.19    | 0.19    | 0.18    | 0.19    | 50.0x                 | 49.7x    |
| oxfmt      | 0.11       | 24  | 9.01    | 9.09    | 9.18    | 9.24    | 9.30    | 8.72    | 9.32    | 1.03x                 | 1.03x    |
| biome-wasm | 0.50       | 24  | 2.01    | 2.02    | 2.03    | 2.04    | 2.05    | 1.90    | 2.05    | 4.68x                 | 4.60x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.5 MB/s, tsv 52.3 MB/s, tsv-wasm 23.6 MB/s, oxfmt 0.5 MB/s, biome-wasm 2.2 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2267/2331 (97%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.51       | 22  | 1946.05  | 1958.19  | 1970.00  | 1975.25  | 2004.24  | 1898.93  | 2012.80  | baseline                      | baseline |
| tsv                | 3.18       | 48  | 314.17   | 315.98   | 317.36   | 317.83   | 318.44   | 309.22   | 318.67   | 6.20x                         | 6.19x    |
| tsv-wasm           | 2.21       | 35  | 453.63   | 454.82   | 457.99   | 460.23   | 461.61   | 443.54   | 462.30   | 4.30x                         | 4.29x    |
| tsv+locations      | 2.19       | 34  | 456.57   | 459.48   | 464.16   | 465.37   | 466.79   | 449.19   | 467.37   | 4.26x                         | 4.26x    |
| tsv-wasm+locations | 1.67       | 27  | 599.07   | 601.12   | 605.26   | 606.33   | 609.07   | 593.61   | 609.93   | 3.25x                         | 3.25x    |
| tsv-internal       | 9.01       | 137 | 110.99   | 111.29   | 111.62   | 112.11   | 112.37   | 109.95   | 112.43   | 17.5x                         | 17.5x    |
| tsv-wasm-internal  | 4.78       | 71  | 209.05   | 209.76   | 210.13   | 210.67   | 211.13   | 207.37   | 211.29   | 9.31x                         | 9.31x    |
| oxc-parser         | 1.01       | 24  | 990.77   | 996.18   | 998.47   | 1000.03  | 1003.29  | 983.95   | 1004.20  | 1.96x                         | 1.96x    |
| oxc-parser-wasm    | 0.68       | 24  | 1466.23  | 1491.61  | 1547.79  | 1566.75  | 1583.50  | 1403.58  | 1587.82  | 1.32x                         | 1.33x    |
| yuku-parser        | 2.10       | 33  | 475.03   | 477.30   | 480.49   | 481.15   | 483.36   | 467.04   | 484.16   | 4.10x                         | 4.10x    |
| yuku-parser-wasm   | 2.79       | 43  | 358.60   | 361.46   | 363.54   | 363.77   | 365.89   | 352.70   | 366.89   | 5.43x                         | 5.43x    |
| swc                | 0.63       | 24  | 1588.76  | 1604.26  | 1606.19  | 1608.57  | 1609.40  | 1581.93  | 1609.52  | 1.22x                         | 1.22x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 13.9 MB/s, tsv 85.9 MB/s, tsv-wasm 59.5 MB/s, tsv+locations 59.0 MB/s, tsv-wasm+locations 45.0 MB/s, tsv-internal 243.1 MB/s, tsv-wasm-internal 129.0 MB/s, oxc-parser 27.2 MB/s, oxc-parser-wasm 18.4 MB/s, yuku-parser 56.8 MB/s, yuku-parser-wasm 75.2 MB/s, swc 16.9 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-internal 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), yuku-parser 5700/5700 (100%), yuku-parser-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.8x tsv-internal, tsv-wasm 2.2x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.05       | 23 | 21.67   | 21.78   | 21.91   | 21.99   | 22.22   | 20.79   | 22.29   | baseline              | baseline |
| tsv         | 2.12       | 33 | 0.47    | 0.47    | 0.47    | 0.48    | 0.48    | 0.47    | 0.48    | 45.5x                 | 45.8x    |
| tsv-wasm    | 1.09       | 22 | 0.92    | 0.92    | 0.93    | 0.93    | 0.93    | 0.91    | 0.93    | 23.4x                 | 23.6x    |
| oxfmt       | 0.88       | 24 | 1.14    | 1.15    | 1.15    | 1.15    | 1.15    | 1.13    | 1.15    | 18.8x                 | 19.0x    |
| biome-wasm  | 0.15       | 22 | 6.86    | 6.91    | 6.93    | 6.93    | 6.93    | 6.73    | 6.93    | 3.14x                 | 3.16x    |
| dprint-wasm | 0.20       | 24 | 4.92    | 4.94    | 4.96    | 4.97    | 4.97    | 4.88    | 4.97    | 4.37x                 | 4.41x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.3 MB/s, tsv 57.1 MB/s, tsv-wasm 29.4 MB/s, oxfmt 23.6 MB/s, biome-wasm 3.9 MB/s, dprint-wasm 5.5 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 27.09      | 408  | 36.81    | 37.74    | 38.47    | 38.89    | 39.63    | 34.23    | 40.60    | baseline                     | baseline |
| tsv                | 117.03     | 1732 | 8.45     | 8.81     | 9.03     | 9.15     | 9.44     | 7.75     | 10.03    | 4.32x                        | 4.35x    |
| tsv-wasm           | 89.01      | 1333 | 11.17    | 11.50    | 11.70    | 11.81    | 12.39    | 10.55    | 12.70    | 3.29x                        | 3.30x    |
| tsv+locations      | 78.56      | 1178 | 12.75    | 13.05    | 13.26    | 13.43    | 13.80    | 11.35    | 14.65    | 2.90x                        | 2.89x    |
| tsv-wasm+locations | 67.59      | 994  | 14.78    | 15.03    | 15.47    | 15.71    | 16.04    | 13.91    | 16.43    | 2.49x                        | 2.49x    |
| tsv-internal       | 276.54     | 3855 | 3.62     | 3.63     | 3.65     | 3.68     | 3.79     | 3.56     | 5.19     | 10.2x                        | 10.2x    |
| tsv-wasm-internal  | 164.70     | 2200 | 6.05     | 6.13     | 6.15     | 6.19     | 6.27     | 6.00     | 6.59     | 6.08x                        | 6.08x    |
| postcss            | 35.18      | 529  | 28.45    | 29.12    | 29.79    | 30.20    | 30.80    | 25.76    | 32.03    | 1.30x                        | 1.29x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 21.1 MB/s, tsv 91.0 MB/s, tsv-wasm 69.2 MB/s, tsv+locations 61.1 MB/s, tsv-wasm+locations 52.6 MB/s, tsv-internal 215.1 MB/s, tsv-wasm-internal 128.1 MB/s, postcss 27.4 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.4x tsv-internal, tsv-wasm 1.9x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 1.17       | 24   | 851.09   | 859.15   | 862.77   | 870.65   | 873.97   | 827.76   | 874.55   | baseline              | baseline |
| tsv        | 141.75     | 1604 | 7.06     | 7.21     | 7.31     | 7.37     | 7.58     | 6.98     | 8.40     | 120.7x                | 120.6x   |
| tsv-wasm   | 85.78      | 1130 | 11.66    | 11.72    | 11.90    | 12.01    | 12.21    | 11.52    | 13.23    | 73.0x                 | 73.0x    |
| oxfmt      | 29.36      | 440  | 34.06    | 34.51    | 35.05    | 35.45    | 35.99    | 31.88    | 37.20    | 25.0x                 | 25.0x    |
| biome-wasm | 6.63       | 93   | 150.85   | 154.91   | 157.02   | 157.40   | 158.44   | 143.11   | 160.11   | 5.65x                 | 5.64x    |
| malva-wasm | 12.15      | 174  | 82.57    | 83.01    | 83.33    | 83.57    | 84.17    | 80.45    | 84.88    | 10.3x                 | 10.3x    |

**Files (intersection):** 188

**Throughput:** prettier 0.9 MB/s, tsv 103.7 MB/s, tsv-wasm 62.7 MB/s, oxfmt 21.5 MB/s, biome-wasm 4.8 MB/s, malva-wasm 8.9 MB/s

**Coverage:** prettier 192/192 (100%), tsv 192/192 (100%), tsv-wasm 192/192 (100%), oxfmt 192/192 (100%), biome-wasm 189/192 (98%), malva-wasm 191/192 (99%)

**Omitted from every row's timed set:** 4 of 192 files, 6.0% of the group's bytes (2.1% of its files) — by row: biome-wasm 3 (1 tool_limit, 2 harvest_artifact); malva-wasm 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

_Note: every `Nx` is speedup form — values > 1 mean self is faster. File counts come from the per-group `Files (intersection):` / `Coverage:` lines and the Comparisons table row labels._

## Binary Sizes

| Binary | Size | Gzipped | vs tsv | vs tsv (gz) |
| --- | ---: | ---: | ---: | ---: |
| tsv-format-wasm | 2.9 MB | 1.1 MB | 0.9x | 0.9x |
| tsv-parse-wasm | 1.1 MB | 435.8 KB | 0.3x | 0.4x |
| tsv-wasm | 3.2 MB | 1.2 MB | — | — |
| biome (wasm) | 64.1 MB | 16.7 MB | 20.1x | 13.6x |
| dprint (wasm) | 4.2 MB | 1.2 MB | 1.3x | 0.9x |
| oxc-parser (wasm) | 1.5 MB | 481.4 KB | 0.5x | 0.4x |
| yuku-parser (wasm) | 718.6 KB | 209.4 KB | 0.2x | 0.2x |
| malva (wasm) | 1.5 MB | 414.0 KB | 0.5x | 0.3x |
| markup_fmt (wasm) | 2.0 MB | 558.7 KB | 0.6x | 0.5x |
| tsv (ffi) | 5.4 MB | 2.6 MB | 1.0x | 1.0x |
| tsv format (ffi) | 3.8 MB | 1.8 MB | 0.7x | 0.7x |
| tsv parse (ffi) | 2.0 MB | 920.2 KB | 0.4x | 0.3x |
| tsv (napi) | 5.4 MB | 2.7 MB | — | — |
| oxc-parser+oxfmt (napi) | 11.3 MB | 4.7 MB | 2.1x | 1.7x |
| oxc-parser (napi) | 2.2 MB | 906.0 KB | 0.4x | 0.3x |
| oxfmt (napi) | 9.1 MB | 3.8 MB | 1.7x | 1.4x |
| yuku-parser (napi) | 692.2 KB | 287.7 KB | 0.1x | 0.1x |
| rsvelte-fmt (binary) | 9.1 MB | 3.6 MB | 1.7x | 1.3x |
| rsvelte compiler (napi) | 17.8 MB | 7.5 MB | 3.3x | 2.8x |
| swc (napi) | 10.7 MB | 10.3 MB | 2.0x | 3.8x |
| svelte + acorn-typescript parsers (js bundle) | 500.5 KB | 124.9 KB | 0.2x | 0.1x |
| prettier + svelte plugin (js bundle) | 2.2 MB | 567.4 KB | 0.7x | 0.5x |
| prettier + parsers (js bundle) | 2.2 MB | 567.5 KB | 0.7x | 0.5x |

_`vs tsv` divides native rows by `tsv (napi)` — the binding this runtime benchmarks (FFI under Deno, N-API under Node/Bun), so the same artifact reads a different ratio in the deno and node/bun reports — and wasm and js-bundle rows by `tsv-wasm`, the portable artifact a JS bundle stands beside. Of tsv's native rows, `tsv (ffi)` and `tsv (napi)` are the profile-guided build the native rows time; `tsv format (ffi)` and `tsv parse (ffi)` are plain builds, sized only. Gzipped ≈ the artifact’s wire size (`gzip -c`, system default level; the `tsv (napi)` platform package also ships the `tsv` CLI binary, so its tarball is larger than this row). `vs tsv (gz)` compares gzipped bytes; `vs tsv` compares raw on-disk bytes. The `js bundle` rows are SYNTHESIZED, not shipped: the canonical tools publish no single artifact, so each is a minified, tree-shaken bundle of the minimum one capability needs (`benches/js/size_bundles/`), built by `deno bundle` during this run._

## Comparisons to tsv (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **110.8x** prettier, **107.3x** oxfmt |
| format typescript (5699f) | **45.5x** prettier, **2.42x** oxfmt |
| format css (188f) | **120.7x** prettier, **4.83x** oxfmt |
| parse svelte (2331f) | **11.6x** svelte/compiler, **11.5x** rsvelte-parse |
| parse typescript (5698f) | **6.20x** acorn-typescript, **3.16x** oxc-parser, **1.51x** yuku-parser, **5.07x** swc |
| parse css (192f) | **4.32x** svelte/compiler, **3.33x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **50.0x** prettier, **10.7x** biome-wasm |
| format typescript (5699f) | **23.4x** prettier, **7.45x** biome-wasm, **5.36x** dprint-wasm |
| format css (188f) | **73.0x** prettier, **12.9x** biome-wasm, **7.06x** malva-wasm |
| parse svelte (2331f) | **7.41x** svelte/compiler |
| parse typescript (5698f) | **4.30x** acorn-typescript, **3.24x** oxc-parser-wasm, **0.79x** yuku-parser-wasm |
| parse css (192f) | **3.29x** svelte/compiler, **2.53x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. yuku-parser (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to within 3 bytes of oxc-parser, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.55x, wasm 1.36x | typescript: native 1.46x, wasm 1.32x | css: native 1.49x, wasm 1.32x

## Unstable Rows

1 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| parse/typescript/oxc-parser-wasm | 3.6% | 3.6% | +6.2% | 1.1% | 24/24 |

## Skipped Files

73 files skipped, 74 unique file+error combinations — Svelte 66, TypeScript 3, CSS 4 files.

**Per-benchmark skip counts:**
- format/svelte: markup-fmt-wasm: 64
- format/css: biome-wasm: 3
- format/svelte: biome-wasm: 2
- parse/typescript: acorn-typescript: 2
- parse/typescript: swc: 1
- format/typescript: biome-wasm: 1
- format/css: malva-wasm: 1

_Per-file detail omitted. Re-run with `--verbose` to include error messages and failure sets per file._
