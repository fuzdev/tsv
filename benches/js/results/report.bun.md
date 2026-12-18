# tsv benchmark results

**Runtime:** bun

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · bun 1.4.5

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-12-18T01:07:22.778Z — tsv 0.13.0 (b67d8d4e)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@f4f0cf7cb](https://github.com/fuzdev/corpora/tree/f4f0cf7cbcfff5d534d032ca9c9e05697a28b7b3) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (N-API, under Node/Bun) measure the N-API addon's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.10.2, prettier-plugin-svelte@4.2.0, oxc-parser@0.163.0, oxfmt@0.83.0, yuku@0.30.2, @biomejs/wasm-bundler@2.6.11, @dprint/typescript@0.104.2, dprint-plugin-malva@0.16.2, dprint-plugin-markup@0.28.0, postcss@8.5.35, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.31

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.6% apart at the median, 2.8% at the 95th percentile and 4.3% at most (132 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.23       | 23  | 811.87   | 820.41   | 832.91   | 839.11   | 846.16   | 790.82   | 848.05   | baseline                     | baseline |
| tsv                         | 15.87      | 239 | 62.91    | 63.97    | 64.90    | 65.56    | 66.64    | 60.32    | 67.50    | 12.9x                        | 12.9x    |
| tsv-wasm                    | 10.03      | 150 | 99.86    | 100.73   | 101.40   | 101.82   | 103.74   | 95.93    | 104.93   | 8.15x                        | 8.13x    |
| tsv+locations               | 10.08      | 152 | 99.01    | 100.66   | 101.89   | 102.60   | 103.78   | 94.79    | 105.73   | 8.20x                        | 8.20x    |
| tsv-wasm+locations          | 7.32       | 111 | 136.47   | 137.94   | 139.60   | 140.28   | 141.03   | 132.60   | 141.83   | 5.95x                        | 5.95x    |
| tsv-wasm-internal           | 24.97      | 332 | 40.01    | 40.39    | 40.56    | 40.72    | 41.22    | 39.57    | 44.18    | 20.3x                        | 20.3x    |
| rsvelte-parse               | 1.25       | 23  | 798.38   | 800.12   | 804.23   | 804.40   | 805.19   | 794.83   | 805.42   | 1.02x                        | 1.02x    |
| rsvelte-parse-skip-expr-loc | 2.04       | 32  | 490.90   | 492.46   | 493.04   | 493.42   | 493.99   | 488.10   | 494.22   | 1.66x                        | 1.65x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 5.4 MB/s, tsv 69.5 MB/s, tsv-wasm 43.9 MB/s, tsv+locations 44.2 MB/s, tsv-wasm+locations 32.1 MB/s, tsv-wasm-internal 109.4 MB/s, rsvelte-parse 5.5 MB/s, rsvelte-parse-skip-expr-loc 8.9 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.5x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.11       | 24  | 9.14    | 9.26    | 9.33    | 9.35    | 9.45    | 8.86    | 9.48    | baseline              | baseline |
| tsv        | 13.37      | 186 | 0.07    | 0.08    | 0.08    | 0.08    | 0.08    | 0.07    | 0.08    | 122.7x                | 122.3x   |
| tsv-wasm   | 5.94       | 88  | 0.17    | 0.17    | 0.17    | 0.17    | 0.17    | 0.17    | 0.17    | 54.5x                 | 54.3x    |
| oxfmt      | 0.11       | 24  | 9.03    | 9.11    | 9.23    | 9.29    | 9.34    | 8.82    | 9.35    | 1.01x                 | 1.01x    |
| biome-wasm | 0.62       | 19  | 1.63    | 1.64    | 1.65    | 1.65    | 1.66    | 1.55    | 1.66    | 5.65x                 | 5.59x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.5 MB/s, tsv 58.5 MB/s, tsv-wasm 26.0 MB/s, oxfmt 0.5 MB/s, biome-wasm 2.7 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2313/2331 (99%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n  | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | -- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.52       | 24 | 1931.70  | 1940.90  | 1957.47  | 1958.14  | 1959.49  | 1881.78  | 1959.88  | baseline                      | baseline |
| tsv                | 3.63       | 56 | 274.75   | 276.39   | 279.10   | 280.46   | 281.83   | 271.66   | 282.73   | 7.01x                         | 7.03x    |
| tsv-wasm           | 2.40       | 37 | 415.65   | 418.49   | 420.19   | 421.01   | 423.75   | 410.75   | 424.37   | 4.64x                         | 4.65x    |
| tsv+locations      | 2.39       | 35 | 418.69   | 420.32   | 423.53   | 425.47   | 425.99   | 407.89   | 426.06   | 4.61x                         | 4.61x    |
| tsv-wasm+locations | 1.78       | 27 | 561.06   | 563.95   | 567.12   | 567.53   | 568.31   | 552.66   | 568.57   | 3.44x                         | 3.44x    |
| tsv-wasm-internal  | 5.07       | 78 | 197.69   | 198.28   | 198.78   | 199.35   | 199.68   | 194.28   | 199.95   | 9.79x                         | 9.77x    |
| oxc-parser         | 0.96       | 23 | 1046.05  | 1050.55  | 1054.69  | 1060.37  | 1063.13  | 1033.49  | 1063.67  | 1.85x                         | 1.85x    |
| oxc-parser-wasm    | 0.67       | 24 | 1498.40  | 1520.90  | 1529.31  | 1532.63  | 1538.66  | 1433.46  | 1540.38  | 1.29x                         | 1.29x    |
| oxc-parser-raw     | 3.85       | 58 | 259.35   | 261.19   | 263.93   | 265.24   | 268.17   | 255.72   | 269.57   | 7.43x                         | 7.45x    |
| yuku               | 3.29       | 50 | 304.11   | 305.78   | 307.48   | 308.80   | 311.61   | 294.28   | 312.87   | 6.35x                         | 6.35x    |
| yuku-wasm          | 2.87       | 45 | 348.57   | 349.96   | 352.10   | 353.47   | 354.65   | 341.96   | 354.66   | 5.54x                         | 5.54x    |
| swc                | 0.64       | 24 | 1550.49  | 1552.62  | 1553.95  | 1554.28  | 1554.63  | 1545.99  | 1554.73  | 1.24x                         | 1.25x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 14.0 MB/s, tsv 98.1 MB/s, tsv-wasm 64.9 MB/s, tsv+locations 64.5 MB/s, tsv-wasm+locations 48.1 MB/s, tsv-wasm-internal 136.9 MB/s, oxc-parser 25.8 MB/s, oxc-parser-wasm 18.0 MB/s, oxc-parser-raw 103.9 MB/s, yuku 88.9 MB/s, yuku-wasm 77.5 MB/s, swc 17.4 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), oxc-parser-raw 5700/5700 (100%), yuku 5700/5700 (100%), yuku-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.1x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.05       | 24 | 20.89   | 21.14   | 21.27   | 21.28   | 21.31   | 20.25   | 21.32   | baseline              | baseline |
| tsv         | 2.38       | 36 | 0.42    | 0.42    | 0.42    | 0.42    | 0.42    | 0.42    | 0.42    | 49.6x                 | 49.7x    |
| tsv-wasm    | 1.18       | 24 | 0.84    | 0.85    | 0.85    | 0.86    | 0.86    | 0.83    | 0.86    | 24.7x                 | 24.7x    |
| oxfmt       | 0.94       | 24 | 1.07    | 1.07    | 1.08    | 1.08    | 1.08    | 1.05    | 1.08    | 19.5x                 | 19.5x    |
| biome-wasm  | 0.21       | 24 | 4.73    | 4.74    | 4.77    | 4.78    | 4.79    | 4.67    | 4.80    | 4.41x                 | 4.42x    |
| dprint-wasm | 0.67       | 18 | 1.49    | 1.50    | 1.51    | 1.51    | 1.51    | 1.49    | 1.51    | 14.0x                 | 14.0x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.3 MB/s, tsv 64.2 MB/s, tsv-wasm 32.0 MB/s, oxfmt 25.3 MB/s, biome-wasm 5.7 MB/s, dprint-wasm 18.1 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 27.22      | 408  | 36.62    | 37.48    | 38.19    | 38.68    | 39.62    | 34.57    | 42.27    | baseline                     | baseline |
| tsv                | 132.44     | 1980 | 7.54     | 7.71     | 7.89     | 8.08     | 8.37     | 6.99     | 8.58     | 4.87x                        | 4.85x    |
| tsv-wasm           | 96.04      | 1440 | 10.38    | 10.67    | 10.80    | 10.92    | 11.49    | 9.82     | 12.36    | 3.53x                        | 3.53x    |
| tsv+locations      | 86.85      | 1298 | 11.57    | 11.78    | 11.98    | 12.10    | 12.48    | 10.51    | 13.11    | 3.19x                        | 3.17x    |
| tsv-wasm+locations | 72.53      | 1073 | 13.75    | 14.07    | 14.41    | 14.57    | 14.86    | 12.87    | 15.46    | 2.66x                        | 2.66x    |
| tsv-wasm-internal  | 169.36     | 2276 | 5.93     | 5.94     | 5.96     | 6.00     | 6.10     | 5.81     | 6.30     | 6.22x                        | 6.18x    |
| postcss            | 37.04      | 557  | 26.98    | 27.68    | 28.27    | 28.75    | 29.17    | 24.56    | 30.23    | 1.36x                        | 1.36x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 21.2 MB/s, tsv 103.0 MB/s, tsv-wasm 74.7 MB/s, tsv+locations 67.6 MB/s, tsv-wasm+locations 56.4 MB/s, tsv-wasm-internal 131.8 MB/s, postcss 28.8 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 1.8x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 1.20       | 23   | 839.02   | 844.45   | 848.26   | 850.08   | 854.21   | 803.58   | 855.36   | baseline              | baseline |
| tsv        | 141.62     | 1890 | 7.04     | 7.16     | 7.29     | 7.36     | 7.59     | 6.95     | 8.47     | 118.0x                | 119.2x   |
| tsv-wasm   | 86.30      | 1154 | 11.59    | 11.64    | 11.81    | 11.92    | 12.13    | 11.47    | 12.91    | 71.9x                 | 72.4x    |
| oxfmt      | 39.72      | 595  | 25.18    | 25.54    | 25.98    | 26.22    | 26.95    | 23.84    | 27.95    | 33.1x                 | 33.3x    |
| biome-wasm | 7.36       | 104  | 135.20   | 140.09   | 142.76   | 144.25   | 145.07   | 128.08   | 145.36   | 6.13x                 | 6.21x    |
| malva-wasm | 28.69      | 399  | 34.84    | 34.98    | 35.25    | 35.42    | 36.15    | 34.46    | 38.89    | 23.9x                 | 24.1x    |

**Files (intersection):** 188

**Throughput:** prettier 0.9 MB/s, tsv 103.6 MB/s, tsv-wasm 63.1 MB/s, oxfmt 29.0 MB/s, biome-wasm 5.4 MB/s, malva-wasm 21.0 MB/s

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
| format svelte (2329f) | **122.7x** prettier, **120.9x** oxfmt |
| format typescript (5699f) | **49.6x** prettier, **2.54x** oxfmt |
| format css (188f) | **118.0x** prettier, **3.57x** oxfmt |
| parse svelte (2331f) | **12.9x** svelte/compiler, **12.7x** rsvelte-parse |
| parse typescript (5698f) | **7.01x** acorn-typescript, **3.80x** oxc-parser, **0.94x** oxc-parser-raw, **1.10x** yuku, **5.63x** swc |
| parse css (192f) | **4.87x** svelte/compiler, **3.58x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **54.5x** prettier, **9.65x** biome-wasm |
| format typescript (5699f) | **24.7x** prettier, **5.59x** biome-wasm, **1.76x** dprint-wasm |
| format css (188f) | **71.9x** prettier, **11.7x** biome-wasm, **3.01x** malva-wasm |
| parse svelte (2331f) | **8.15x** svelte/compiler |
| parse typescript (5698f) | **4.64x** acorn-typescript, **3.59x** oxc-parser-wasm, **0.84x** yuku-wasm |
| parse css (192f) | **3.53x** svelte/compiler, **2.59x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. oxc-parser-raw is the same native parse as oxc-parser and hands JS the identical tree (byte parity graded per file), but crosses the boundary as a shared buffer that a generated JS deserializer builds the objects from instead of a JSON string — oxc’s `rawTransfer` option. Deserialization is eager and complete before `parseSync` returns, so the row materializes the full tree like tsv’s default rows, by the same kind of transfer: tsv’s rows also cross as a binary buffer (the tape) written straight from the AST and built into objects by a generated decoder, as oxc’s does. Native only. yuku (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to exactly oxc-parser’s length, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.57x, wasm 1.37x | typescript: native 1.52x, wasm 1.35x | css: native 1.52x, wasm 1.32x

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
