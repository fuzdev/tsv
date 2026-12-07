# tsv benchmark results

**Runtime:** bun

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · bun 1.4.5

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-12-06T23:00:41.315Z — tsv 0.10.0 (98ab4dd7)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@e6e8f9111](https://github.com/fuzdev/corpora/tree/e6e8f911158039b162644eaee44f79b14e287749) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (N-API, under Node/Bun) measure the N-API addon's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.10.2, prettier-plugin-svelte@4.2.0, oxc-parser@0.161.0, oxfmt@0.81.0, yuku@0.30.0, @biomejs/wasm-bundler@2.6.10, @dprint/typescript@0.104.0, dprint-plugin-malva@0.16.1, dprint-plugin-markup@0.28.0, postcss@8.5.34, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.30

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.6% apart at the median, 2.4% at the 95th percentile and 3.6% at most (126 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.22       | 24  | 827.58   | 834.65   | 837.19   | 841.43   | 852.53   | 782.30   | 855.65   | baseline                     | baseline |
| tsv                         | 14.05      | 212 | 71.02    | 72.30    | 73.17    | 73.74    | 74.53    | 68.51    | 74.91    | 11.5x                        | 11.7x    |
| tsv-wasm                    | 9.08       | 136 | 110.13   | 110.87   | 111.62   | 112.02   | 113.26   | 107.99   | 113.58   | 7.42x                        | 7.51x    |
| tsv+locations               | 9.26       | 140 | 108.12   | 109.07   | 110.02   | 110.70   | 111.27   | 104.25   | 111.93   | 7.57x                        | 7.65x    |
| tsv-wasm+locations          | 6.65       | 101 | 149.88   | 152.04   | 153.57   | 154.28   | 158.07   | 145.02   | 160.51   | 5.44x                        | 5.52x    |
| tsv-wasm-internal           | 24.01      | 330 | 41.63    | 41.99    | 42.16    | 42.47    | 43.00    | 40.96    | 43.45    | 19.6x                        | 19.9x    |
| rsvelte-parse               | 1.24       | 24  | 804.93   | 808.31   | 810.48   | 810.57   | 810.88   | 795.22   | 810.96   | 1.02x                        | 1.03x    |
| rsvelte-parse-skip-expr-loc | 2.02       | 31  | 495.30   | 496.64   | 499.04   | 500.15   | 502.37   | 489.41   | 502.95   | 1.65x                        | 1.67x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 5.4 MB/s, tsv 61.6 MB/s, tsv-wasm 39.8 MB/s, tsv+locations 40.6 MB/s, tsv-wasm+locations 29.2 MB/s, tsv-wasm-internal 105.2 MB/s, rsvelte-parse 5.4 MB/s, rsvelte-parse-skip-expr-loc 8.9 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.6x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.11       | 22  | 8.99    | 9.11    | 9.22    | 9.24    | 9.26    | 8.87    | 9.27    | baseline              | baseline |
| tsv        | 11.80      | 171 | 0.08    | 0.09    | 0.09    | 0.09    | 0.09    | 0.08    | 0.09    | 106.6x                | 106.2x   |
| tsv-wasm   | 5.41       | 83  | 0.18    | 0.19    | 0.19    | 0.19    | 0.19    | 0.18    | 0.19    | 48.9x                 | 48.7x    |
| oxfmt      | 0.11       | 24  | 9.06    | 9.25    | 9.38    | 9.45    | 9.46    | 8.80    | 9.46    | 0.99x                 | 0.99x    |
| biome-wasm | 0.62       | 23  | 1.63    | 1.65    | 1.66    | 1.67    | 1.68    | 1.53    | 1.68    | 5.60x                 | 5.52x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.5 MB/s, tsv 51.6 MB/s, tsv-wasm 23.7 MB/s, oxfmt 0.5 MB/s, biome-wasm 2.7 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2313/2331 (99%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n  | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | -- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.52       | 24 | 1936.14  | 1952.63  | 1963.61  | 1969.38  | 1972.32  | 1902.54  | 1972.99  | baseline                      | baseline |
| tsv                | 3.18       | 47 | 314.44   | 315.96   | 317.73   | 318.76   | 319.63   | 311.00   | 320.17   | 6.17x                         | 6.16x    |
| tsv-wasm           | 2.18       | 32 | 459.01   | 460.61   | 462.03   | 462.68   | 464.38   | 455.16   | 464.89   | 4.23x                         | 4.22x    |
| tsv+locations      | 2.16       | 33 | 463.60   | 466.27   | 467.58   | 468.00   | 469.33   | 449.18   | 469.86   | 4.19x                         | 4.18x    |
| tsv-wasm+locations | 1.64       | 26 | 608.89   | 610.48   | 613.82   | 615.49   | 617.31   | 602.71   | 617.93   | 3.19x                         | 3.18x    |
| tsv-wasm-internal  | 4.80       | 69 | 208.25   | 209.69   | 210.53   | 211.18   | 213.33   | 206.08   | 214.30   | 9.31x                         | 9.30x    |
| oxc-parser         | 0.95       | 24 | 1055.60  | 1062.54  | 1063.86  | 1064.29  | 1064.77  | 1037.38  | 1064.90  | 1.84x                         | 1.83x    |
| yuku               | 3.31       | 51 | 302.21   | 303.46   | 305.32   | 305.83   | 308.22   | 295.62   | 309.54   | 6.43x                         | 6.41x    |
| yuku-wasm          | 2.84       | 45 | 355.13   | 356.78   | 358.14   | 358.54   | 358.97   | 338.44   | 359.08   | 5.51x                         | 5.45x    |
| swc                | 0.61       | 23 | 1631.78  | 1634.30  | 1635.95  | 1636.82  | 1638.26  | 1624.80  | 1638.64  | 1.19x                         | 1.19x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 13.9 MB/s, tsv 85.8 MB/s, tsv-wasm 58.8 MB/s, tsv+locations 58.3 MB/s, tsv-wasm+locations 44.3 MB/s, tsv-wasm-internal 129.5 MB/s, oxc-parser 25.6 MB/s, yuku 89.4 MB/s, yuku-wasm 76.5 MB/s, swc 16.5 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), yuku 5700/5700 (100%), yuku-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.2x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.05       | 23 | 20.65   | 20.89   | 21.00   | 21.01   | 21.31   | 20.06   | 21.40   | baseline              | baseline |
| tsv         | 2.09       | 29 | 0.48    | 0.48    | 0.48    | 0.48    | 0.48    | 0.47    | 0.48    | 43.2x                 | 43.3x    |
| tsv-wasm    | 1.08       | 22 | 0.93    | 0.93    | 0.93    | 0.93    | 0.93    | 0.92    | 0.93    | 22.3x                 | 22.3x    |
| oxfmt       | 0.92       | 24 | 1.09    | 1.10    | 1.10    | 1.11    | 1.11    | 1.07    | 1.11    | 19.0x                 | 19.0x    |
| biome-wasm  | 0.21       | 24 | 4.78    | 4.81    | 4.83    | 4.84    | 4.84    | 4.71    | 4.84    | 4.31x                 | 4.32x    |
| dprint-wasm | 0.67       | 20 | 1.50    | 1.50    | 1.51    | 1.51    | 1.51    | 1.48    | 1.51    | 13.8x                 | 13.8x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.3 MB/s, tsv 56.5 MB/s, tsv-wasm 29.2 MB/s, oxfmt 24.9 MB/s, biome-wasm 5.6 MB/s, dprint-wasm 18.1 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 26.55      | 399  | 37.52    | 38.43    | 39.20    | 39.79    | 40.67    | 35.49    | 41.11    | baseline                     | baseline |
| tsv                | 117.30     | 1729 | 8.42     | 8.77     | 9.00     | 9.11     | 9.31     | 7.96     | 9.62     | 4.42x                        | 4.46x    |
| tsv-wasm           | 90.13      | 1348 | 11.01    | 11.38    | 11.56    | 11.69    | 12.29    | 10.48    | 16.21    | 3.39x                        | 3.41x    |
| tsv+locations      | 79.71      | 1195 | 12.55    | 12.86    | 13.12    | 13.27    | 13.65    | 11.38    | 15.53    | 3.00x                        | 2.99x    |
| tsv-wasm+locations | 68.23      | 983  | 14.63    | 14.87    | 15.29    | 15.48    | 15.85    | 13.93    | 16.20    | 2.57x                        | 2.57x    |
| tsv-wasm-internal  | 166.02     | 2192 | 6.02     | 6.05     | 6.08     | 6.12     | 6.23     | 5.98     | 10.01    | 6.25x                        | 6.23x    |
| postcss            | 37.09      | 558  | 26.91    | 27.65    | 28.23    | 28.52    | 28.94    | 24.87    | 29.36    | 1.40x                        | 1.39x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 20.7 MB/s, tsv 91.3 MB/s, tsv-wasm 70.1 MB/s, tsv+locations 62.0 MB/s, tsv-wasm+locations 53.1 MB/s, tsv-wasm-internal 129.2 MB/s, postcss 28.9 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 1.8x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 1.21       | 24   | 827.76   | 840.51   | 844.62   | 845.45   | 849.76   | 806.55   | 851.02   | baseline              | baseline |
| tsv        | 137.85     | 1655 | 7.25     | 7.40     | 7.51     | 7.55     | 7.86     | 7.15     | 8.36     | 114.2x                | 114.2x   |
| tsv-wasm   | 84.22      | 1101 | 11.89    | 11.96    | 12.13    | 12.29    | 12.45    | 11.70    | 13.46    | 69.8x                 | 69.6x    |
| oxfmt      | 31.98      | 473  | 31.27    | 31.66    | 32.11    | 32.46    | 32.97    | 29.63    | 33.87    | 26.5x                 | 26.5x    |
| biome-wasm | 7.33       | 102  | 135.51   | 141.72   | 143.36   | 144.29   | 145.21   | 128.07   | 146.07   | 6.07x                 | 6.11x    |
| malva-wasm | 12.14      | 179  | 82.15    | 83.69    | 84.04    | 84.35    | 84.74    | 80.30    | 85.07    | 10.1x                 | 10.1x    |

**Files (intersection):** 188

**Throughput:** prettier 0.9 MB/s, tsv 100.8 MB/s, tsv-wasm 61.6 MB/s, oxfmt 23.4 MB/s, biome-wasm 5.4 MB/s, malva-wasm 8.9 MB/s

**Coverage:** prettier 192/192 (100%), tsv 192/192 (100%), tsv-wasm 192/192 (100%), oxfmt 192/192 (100%), biome-wasm 189/192 (98%), malva-wasm 191/192 (99%)

**Omitted from every row's timed set:** 4 of 192 files, 6.0% of the group's bytes (2.1% of its files) — by row: biome-wasm 3 (1 tool_limit, 2 harvest_artifact); malva-wasm 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

_Note: every `Nx` is speedup form — values > 1 mean self is faster. File counts come from the per-group `Files (intersection):` / `Coverage:` lines and the Comparisons table row labels._

## Binary Sizes

| Binary | Size | of which JS | Gzipped | vs tsv | vs tsv (gz) |
| --- | ---: | ---: | ---: | ---: | ---: |
| tsv-format-wasm | 3.0 MB | 14.6 KB | 1.2 MB | 0.9x | 0.9x |
| tsv-parse-wasm | 1.3 MB | 194.8 KB | 474.0 KB | 0.4x | 0.4x |
| tsv-wasm | 3.5 MB | 204.0 KB | 1.3 MB | — | — |
| biome (wasm) | 65.8 MB | 12.8 KB | 18.1 MB | 18.8x | 13.9x |
| dprint (wasm) | 3.7 MB | 13.7 KB | 1.1 MB | 1.0x | 0.8x |
| oxc-parser (wasm) | 2.2 MB | 301.2 KB | 687.1 KB | 0.6x | 0.5x |
| yuku (wasm) | 1.8 MB | 208.2 KB | 452.9 KB | 0.5x | 0.3x |
| malva (wasm) | 1.5 MB | — | 383.9 KB | 0.4x | 0.3x |
| markup_fmt (wasm) | 2.0 MB | — | 568.1 KB | 0.6x | 0.4x |
| tsv (ffi) | 5.4 MB | — | 2.7 MB | 0.9x | 1.0x |
| tsv format (ffi) | 4.0 MB | — | 1.9 MB | 0.7x | 0.7x |
| tsv parse (ffi) | 2.1 MB | — | 933.1 KB | 0.4x | 0.3x |
| tsv (napi) | 5.7 MB | 192.9 KB | 2.8 MB | — | — |
| oxc-parser+oxfmt (napi) | 20.2 MB | 7.6 MB | 7.5 MB | 3.5x | 2.7x |
| oxc-parser (napi) | 2.8 MB | 25.7 KB | 1.2 MB | 0.5x | 0.4x |
| oxfmt (napi) | 17.3 MB | 7.5 MB | 6.3 MB | 3.0x | 2.3x |
| yuku (napi) | 2.0 MB | 208.6 KB | 689.7 KB | 0.3x | 0.3x |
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
| format svelte (2329f) | **106.6x** prettier, **107.2x** oxfmt |
| format typescript (5699f) | **43.2x** prettier, **2.27x** oxfmt |
| format css (188f) | **114.2x** prettier, **4.31x** oxfmt |
| parse svelte (2331f) | **11.5x** svelte/compiler, **11.3x** rsvelte-parse |
| parse typescript (5698f) | **6.17x** acorn-typescript, **3.35x** oxc-parser, **0.96x** yuku, **5.19x** swc |
| parse css (192f) | **4.42x** svelte/compiler, **3.16x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **48.9x** prettier, **8.73x** biome-wasm |
| format typescript (5699f) | **22.3x** prettier, **5.17x** biome-wasm, **1.62x** dprint-wasm |
| format css (188f) | **69.8x** prettier, **11.5x** biome-wasm, **6.94x** malva-wasm |
| parse svelte (2331f) | **7.42x** svelte/compiler |
| parse typescript (5698f) | **4.23x** acorn-typescript, **0.77x** yuku-wasm |
| parse css (192f) | **3.39x** svelte/compiler, **2.43x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. yuku (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to exactly oxc-parser’s length, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.52x, wasm 1.36x | typescript: native 1.47x, wasm 1.33x | css: native 1.47x, wasm 1.32x

## Unstable Rows

1 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| format/css/biome-wasm | 4.0% | 4.0% | +5.5% | 1.8% | 102/102 |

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
