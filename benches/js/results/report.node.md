# tsv benchmark results

**Runtime:** node

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · node 26.13.0

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-12-05T17:39:59.420Z — tsv 0.9.0 (f08be8a8)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@e6e8f9111](https://github.com/fuzdev/corpora/tree/e6e8f911158039b162644eaee44f79b14e287749) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (N-API, under Node/Bun) measure the N-API addon's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.9.10, prettier-plugin-svelte@4.1.1, oxc-parser@0.161.0, @oxc-parser/binding-wasm32-wasi@0.142.0, oxfmt@0.81.0, yuku@0.30.0, @biomejs/wasm-bundler@2.6.10, @dprint/typescript@0.103.4, dprint-plugin-malva@0.16.1, dprint-plugin-markup@0.28.0, postcss@8.5.34, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.22

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.5% apart at the median, 2.5% at the 95th percentile and 11.0% at most (132 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.29       | 23  | 772.40   | 778.50   | 780.34   | 780.99   | 782.18   | 760.30   | 782.51   | baseline                     | baseline |
| tsv                         | 15.85      | 235 | 62.97    | 63.43    | 63.98    | 64.26    | 65.54    | 62.32    | 77.75    | 12.2x                        | 12.3x    |
| tsv-wasm                    | 10.27      | 147 | 97.39    | 97.72    | 98.35    | 98.58    | 99.21    | 96.39    | 99.22    | 7.93x                        | 7.93x    |
| tsv+locations               | 11.30      | 168 | 87.25    | 91.43    | 92.11    | 92.44    | 93.22    | 85.73    | 93.44    | 8.73x                        | 8.85x    |
| tsv-wasm+locations          | 8.21       | 123 | 121.92   | 122.47   | 122.77   | 122.98   | 123.58   | 120.28   | 124.18   | 6.34x                        | 6.34x    |
| tsv-wasm-internal           | 24.10      | 327 | 41.48    | 41.64    | 42.01    | 42.25    | 42.67    | 41.17    | 44.63    | 18.6x                        | 18.6x    |
| rsvelte-parse               | 0.95       | 23  | 1045.80  | 1059.75  | 1062.30  | 1065.69  | 1066.54  | 1038.75  | 1066.61  | 0.74x                        | 0.74x    |
| rsvelte-parse-skip-expr-loc | 1.60       | 21  | 626.66   | 627.92   | 629.42   | 630.03   | 631.47   | 618.54   | 631.90   | 1.24x                        | 1.23x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 5.7 MB/s, tsv 69.5 MB/s, tsv-wasm 45.0 MB/s, tsv+locations 49.5 MB/s, tsv-wasm+locations 35.9 MB/s, tsv-wasm-internal 105.6 MB/s, rsvelte-parse 4.2 MB/s, rsvelte-parse-skip-expr-loc 7.0 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.3x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.09       | 22  | 11.03   | 11.08   | 11.12   | 11.14   | 11.16   | 10.93   | 11.16   | baseline              | baseline |
| tsv        | 11.93      | 161 | 0.08    | 0.08    | 0.08    | 0.08    | 0.09    | 0.08    | 0.09    | 131.6x                | 131.5x   |
| tsv-wasm   | 5.54       | 83  | 0.18    | 0.18    | 0.18    | 0.18    | 0.18    | 0.18    | 0.18    | 61.1x                 | 61.1x    |
| oxfmt      | 0.09       | 23  | 10.83   | 10.90   | 10.98   | 10.99   | 11.15   | 10.74   | 11.20   | 1.02x                 | 1.02x    |
| biome-wasm | 0.65       | 23  | 1.53    | 1.54    | 1.55    | 1.55    | 1.55    | 1.51    | 1.55    | 7.21x                 | 7.21x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.4 MB/s, tsv 52.2 MB/s, tsv-wasm 24.2 MB/s, oxfmt 0.4 MB/s, biome-wasm 2.9 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2313/2331 (99%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n  | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | -- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.46       | 24 | 2187.97  | 2217.16  | 2226.15  | 2228.04  | 2234.81  | 2151.41  | 2236.83  | baseline                      | baseline |
| tsv                | 3.45       | 54 | 289.31   | 291.64   | 293.02   | 293.61   | 295.29   | 287.08   | 295.86   | 7.57x                         | 7.56x    |
| tsv-wasm           | 2.32       | 36 | 430.20   | 432.24   | 433.95   | 434.57   | 434.74   | 428.44   | 434.76   | 5.10x                         | 5.09x    |
| tsv+locations      | 2.50       | 39 | 401.05   | 401.66   | 403.39   | 403.87   | 404.91   | 395.61   | 405.02   | 5.48x                         | 5.46x    |
| tsv-wasm+locations | 1.85       | 29 | 540.72   | 542.27   | 542.69   | 542.91   | 546.30   | 535.97   | 547.63   | 4.06x                         | 4.05x    |
| tsv-wasm-internal  | 4.67       | 71 | 214.27   | 214.76   | 215.17   | 215.64   | 216.57   | 213.35   | 218.19   | 10.2x                         | 10.2x    |
| oxc-parser         | 0.51       | 23 | 1937.72  | 1966.24  | 1978.00  | 1984.37  | 1988.15  | 1919.03  | 1989.06  | 1.13x                         | 1.13x    |
| oxc-parser-wasm    | 0.49       | 24 | 2044.89  | 2054.19  | 2059.44  | 2062.15  | 2068.22  | 2025.06  | 2069.94  | 1.07x                         | 1.07x    |
| oxc-parser-raw     | 2.18       | 31 | 461.73   | 471.06   | 495.76   | 496.45   | 501.65   | 432.40   | 503.86   | 4.78x                         | 4.74x    |
| yuku               | 3.85       | 59 | 259.33   | 261.50   | 263.81   | 265.27   | 266.67   | 256.17   | 267.94   | 8.44x                         | 8.44x    |
| yuku-wasm          | 3.19       | 48 | 313.54   | 314.51   | 315.33   | 315.77   | 316.95   | 311.00   | 317.85   | 7.00x                         | 6.98x    |
| swc                | 0.42       | 23 | 2403.48  | 2411.42  | 2414.55  | 2416.74  | 2417.80  | 2377.66  | 2418.00  | 0.91x                         | 0.91x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 12.3 MB/s, tsv 93.1 MB/s, tsv-wasm 62.6 MB/s, tsv+locations 67.3 MB/s, tsv-wasm+locations 49.9 MB/s, tsv-wasm-internal 125.9 MB/s, oxc-parser 13.9 MB/s, oxc-parser-wasm 13.2 MB/s, oxc-parser-raw 58.7 MB/s, yuku 103.8 MB/s, yuku-wasm 86.0 MB/s, swc 11.2 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), oxc-parser-raw 5700/5700 (100%), yuku 5700/5700 (100%), yuku-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.0x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.04       | 24 | 22.53   | 22.71   | 22.83   | 22.88   | 22.90   | 22.09   | 22.90   | baseline              | baseline |
| tsv         | 2.13       | 29 | 0.47    | 0.47    | 0.47    | 0.47    | 0.47    | 0.47    | 0.47    | 47.9x                 | 47.8x    |
| tsv-wasm    | 1.11       | 23 | 0.90    | 0.91    | 0.91    | 0.91    | 0.91    | 0.90    | 0.91    | 24.9x                 | 25.0x    |
| oxfmt       | 0.90       | 21 | 1.11    | 1.11    | 1.11    | 1.12    | 1.12    | 1.09    | 1.12    | 20.3x                 | 20.3x    |
| biome-wasm  | 0.21       | 22 | 4.71    | 4.73    | 4.75    | 4.75    | 4.75    | 4.68    | 4.75    | 4.79x                 | 4.79x    |
| dprint-wasm | 0.64       | 24 | 1.55    | 1.56    | 1.56    | 1.56    | 1.56    | 1.55    | 1.56    | 14.5x                 | 14.5x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.2 MB/s, tsv 57.4 MB/s, tsv-wasm 29.8 MB/s, oxfmt 24.4 MB/s, biome-wasm 5.7 MB/s, dprint-wasm 17.4 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 52.43      | 774  | 18.98    | 19.31    | 19.63    | 19.84    | 20.19    | 18.47    | 20.70    | baseline                     | baseline |
| tsv                | 128.95     | 1582 | 7.76     | 7.95     | 8.23     | 8.36     | 8.56     | 7.59     | 9.15     | 2.46x                        | 2.45x    |
| tsv-wasm           | 90.33      | 1180 | 11.04    | 11.24    | 11.37    | 11.52    | 11.69    | 10.89    | 15.35    | 1.72x                        | 1.72x    |
| tsv+locations      | 99.25      | 1485 | 10.05    | 10.25    | 10.31    | 10.40    | 10.65    | 9.75     | 11.23    | 1.89x                        | 1.89x    |
| tsv-wasm+locations | 74.97      | 1111 | 13.36    | 13.44    | 13.52    | 13.63    | 14.02    | 13.08    | 17.19    | 1.43x                        | 1.42x    |
| tsv-wasm-internal  | 152.40     | 2014 | 6.56     | 6.60     | 6.63     | 6.67     | 6.79     | 6.50     | 7.03     | 2.91x                        | 2.89x    |
| postcss            | 45.11      | 643  | 22.20    | 22.34    | 22.55    | 22.68    | 22.95    | 21.82    | 26.66    | 0.86x                        | 0.86x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 40.8 MB/s, tsv 100.3 MB/s, tsv-wasm 70.3 MB/s, tsv+locations 77.2 MB/s, tsv-wasm+locations 58.3 MB/s, tsv-wasm-internal 118.6 MB/s, postcss 35.1 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 1.7x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 0.96       | 23   | 1043.31  | 1053.54  | 1057.89  | 1058.19  | 1059.52  | 1012.91  | 1059.91  | baseline              | baseline |
| tsv        | 135.32     | 1844 | 7.38     | 7.44     | 7.50     | 7.56     | 7.73     | 7.31     | 7.94     | 140.7x                | 141.4x   |
| tsv-wasm   | 80.88      | 1010 | 12.36    | 12.47    | 12.56    | 12.62    | 12.85    | 12.25    | 16.77    | 84.1x                 | 84.4x    |
| oxfmt      | 30.96      | 461  | 32.33    | 32.74    | 33.18    | 33.54    | 34.15    | 30.37    | 34.94    | 32.2x                 | 32.3x    |
| biome-wasm | 7.17       | 102  | 139.69   | 142.46   | 143.46   | 143.83   | 144.67   | 135.18   | 144.77   | 7.45x                 | 7.47x    |
| malva-wasm | 14.15      | 197  | 70.65    | 70.91    | 71.37    | 71.64    | 71.83    | 70.17    | 71.90    | 14.7x                 | 14.8x    |

**Files (intersection):** 188

**Throughput:** prettier 0.7 MB/s, tsv 99.0 MB/s, tsv-wasm 59.1 MB/s, oxfmt 22.6 MB/s, biome-wasm 5.2 MB/s, malva-wasm 10.3 MB/s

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
| format svelte (2329f) | **131.6x** prettier, **129.5x** oxfmt |
| format typescript (5699f) | **47.9x** prettier, **2.36x** oxfmt |
| format css (188f) | **140.7x** prettier, **4.37x** oxfmt |
| parse svelte (2331f) | **12.2x** svelte/compiler, **16.6x** rsvelte-parse |
| parse typescript (5698f) | **7.57x** acorn-typescript, **6.71x** oxc-parser, **1.59x** oxc-parser-raw, **0.90x** yuku, **8.27x** swc |
| parse css (192f) | **2.46x** svelte/compiler, **2.86x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **61.1x** prettier, **8.48x** biome-wasm |
| format typescript (5699f) | **24.9x** prettier, **5.20x** biome-wasm, **1.72x** dprint-wasm |
| format css (188f) | **84.1x** prettier, **11.3x** biome-wasm, **5.72x** malva-wasm |
| parse svelte (2331f) | **7.93x** svelte/compiler |
| parse typescript (5698f) | **5.10x** acorn-typescript, **4.75x** oxc-parser-wasm, **0.73x** yuku-wasm |
| parse css (192f) | **1.72x** svelte/compiler, **2.00x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. oxc-parser-raw is the same native parse as oxc-parser and hands JS the identical tree (byte parity graded per file), but crosses the boundary as a shared buffer that a generated JS deserializer builds the objects from instead of a JSON string — oxc’s undocumented `experimentalRawTransfer`. Deserialization is eager and complete before `parseSync` returns, so the row materializes the full tree like tsv’s default rows, by the same kind of transfer: tsv’s rows also cross as a binary buffer (the tape) written straight from the AST and built into objects by a generated decoder, as oxc’s does. Native only, and absent under Bun, where oxc does not support raw transfer. yuku (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to exactly oxc-parser’s length, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.40x, wasm 1.25x | typescript: native 1.38x, wasm 1.25x | css: native 1.30x, wasm 1.20x

## Unstable Rows

2 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| parse/typescript/oxc-parser-raw | 4.9% | 4.7% | -2.0% | 11.0% | 31/34 |
| parse/svelte/tsv+locations | 2.8% | 2.8% | -0.2% | 6.4% | 168/171 |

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
