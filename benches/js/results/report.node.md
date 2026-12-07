# tsv benchmark results

**Runtime:** node

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · node 26.13.0

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-12-06T22:05:58.246Z — tsv 0.10.0 (98ab4dd7)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@e6e8f9111](https://github.com/fuzdev/corpora/tree/e6e8f911158039b162644eaee44f79b14e287749) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (N-API, under Node/Bun) measure the N-API addon's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.10.2, prettier-plugin-svelte@4.2.0, oxc-parser@0.161.0, oxfmt@0.81.0, yuku@0.30.0, @biomejs/wasm-bundler@2.6.10, @dprint/typescript@0.104.0, dprint-plugin-malva@0.16.1, dprint-plugin-markup@0.28.0, postcss@8.5.34, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.30

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.5% apart at the median, 2.1% at the 95th percentile and 7.1% at most (132 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.29       | 23  | 774.65   | 782.69   | 785.48   | 787.26   | 788.59   | 761.57   | 788.91   | baseline                     | baseline |
| tsv                         | 15.98      | 235 | 62.50    | 62.98    | 63.39    | 63.76    | 69.59    | 61.40    | 80.81    | 12.4x                        | 12.4x    |
| tsv-wasm                    | 10.27      | 151 | 97.05    | 98.40    | 98.85    | 99.12    | 99.52    | 96.13    | 100.74   | 7.98x                        | 7.98x    |
| tsv+locations               | 11.51      | 173 | 86.78    | 87.29    | 87.90    | 88.19    | 88.66    | 85.37    | 89.82    | 8.94x                        | 8.93x    |
| tsv-wasm+locations          | 8.17       | 121 | 122.39   | 123.00   | 123.63   | 123.78   | 124.42   | 121.21   | 126.42   | 6.34x                        | 6.33x    |
| tsv-wasm-internal           | 23.89      | 324 | 41.89    | 42.03    | 42.33    | 42.61    | 42.89    | 41.39    | 45.88    | 18.6x                        | 18.5x    |
| rsvelte-parse               | 0.94       | 24  | 1064.29  | 1069.70  | 1073.65  | 1076.30  | 1078.87  | 1057.23  | 1079.52  | 0.73x                        | 0.73x    |
| rsvelte-parse-skip-expr-loc | 1.62       | 25  | 620.49   | 621.60   | 622.29   | 622.65   | 623.27   | 613.92   | 623.44   | 1.25x                        | 1.25x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 5.6 MB/s, tsv 70.0 MB/s, tsv-wasm 45.0 MB/s, tsv+locations 50.4 MB/s, tsv-wasm+locations 35.8 MB/s, tsv-wasm-internal 104.7 MB/s, rsvelte-parse 4.1 MB/s, rsvelte-parse-skip-expr-loc 7.1 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.3x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.09       | 24  | 11.14   | 11.18   | 11.20   | 11.21   | 11.21   | 11.05   | 11.22   | baseline              | baseline |
| tsv        | 11.74      | 163 | 0.09    | 0.09    | 0.09    | 0.09    | 0.09    | 0.08    | 0.09    | 130.8x                | 130.8x   |
| tsv-wasm   | 5.50       | 84  | 0.18    | 0.18    | 0.18    | 0.18    | 0.19    | 0.18    | 0.19    | 61.3x                 | 61.4x    |
| oxfmt      | 0.09       | 24  | 10.91   | 10.95   | 10.97   | 10.98   | 11.00   | 10.82   | 11.00   | 1.02x                 | 1.02x    |
| biome-wasm | 0.66       | 23  | 1.52    | 1.53    | 1.54    | 1.54    | 1.54    | 1.51    | 1.55    | 7.30x                 | 7.31x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.4 MB/s, tsv 51.4 MB/s, tsv-wasm 24.1 MB/s, oxfmt 0.4 MB/s, biome-wasm 2.9 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2313/2331 (99%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n  | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | -- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.45       | 21 | 2166.93  | 2293.42  | 2298.38  | 2302.09  | 2304.28  | 2144.15  | 2304.76  | baseline                      | baseline |
| tsv                | 3.44       | 53 | 290.92   | 291.65   | 292.44   | 292.74   | 293.87   | 288.11   | 294.90   | 7.57x                         | 7.45x    |
| tsv-wasm           | 2.31       | 34 | 431.44   | 434.97   | 437.78   | 438.24   | 439.44   | 428.59   | 439.93   | 5.09x                         | 5.02x    |
| tsv+locations      | 2.50       | 39 | 400.34   | 402.38   | 403.09   | 403.70   | 406.14   | 396.75   | 406.51   | 5.50x                         | 5.41x    |
| tsv-wasm+locations | 1.84       | 29 | 543.02   | 543.82   | 545.20   | 545.72   | 546.84   | 540.13   | 547.16   | 4.06x                         | 3.99x    |
| tsv-wasm-internal  | 4.69       | 72 | 213.45   | 213.91   | 214.32   | 214.48   | 214.66   | 211.90   | 214.99   | 10.3x                         | 10.2x    |
| oxc-parser         | 0.52       | 24 | 1937.32  | 1943.09  | 1954.03  | 1958.89  | 1959.85  | 1924.88  | 1959.98  | 1.14x                         | 1.12x    |
| oxc-parser-wasm    | 0.50       | 21 | 2013.45  | 2021.28  | 2026.34  | 2028.48  | 2036.15  | 1985.60  | 2038.36  | 1.09x                         | 1.08x    |
| oxc-parser-raw     | 2.22       | 29 | 453.32   | 465.82   | 474.17   | 484.00   | 492.03   | 431.69   | 492.05   | 4.90x                         | 4.78x    |
| yuku               | 3.84       | 59 | 261.34   | 262.99   | 264.99   | 266.09   | 266.90   | 254.34   | 267.41   | 8.45x                         | 8.29x    |
| yuku-wasm          | 3.20       | 50 | 311.31   | 314.81   | 316.20   | 316.79   | 317.62   | 307.99   | 318.22   | 7.06x                         | 6.96x    |
| swc                | 0.40       | 24 | 2510.65  | 2517.21  | 2523.65  | 2526.66  | 2531.89  | 2493.67  | 2533.31  | 0.88x                         | 0.86x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 12.2 MB/s, tsv 92.8 MB/s, tsv-wasm 62.3 MB/s, tsv+locations 67.3 MB/s, tsv-wasm+locations 49.7 MB/s, tsv-wasm-internal 126.5 MB/s, oxc-parser 13.9 MB/s, oxc-parser-wasm 13.4 MB/s, oxc-parser-raw 60.0 MB/s, yuku 103.5 MB/s, yuku-wasm 86.4 MB/s, swc 10.7 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), oxc-parser-raw 5700/5700 (100%), yuku 5700/5700 (100%), yuku-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.0x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.05       | 24 | 21.68   | 21.94   | 22.00   | 22.09   | 22.12   | 21.54   | 22.12   | baseline              | baseline |
| tsv         | 2.08       | 31 | 0.48    | 0.48    | 0.48    | 0.48    | 0.48    | 0.48    | 0.48    | 45.3x                 | 45.1x    |
| tsv-wasm    | 1.09       | 24 | 0.92    | 0.92    | 0.92    | 0.92    | 0.92    | 0.92    | 0.92    | 23.7x                 | 23.6x    |
| oxfmt       | 0.89       | 24 | 1.12    | 1.13    | 1.14    | 1.14    | 1.14    | 1.08    | 1.14    | 19.4x                 | 19.3x    |
| biome-wasm  | 0.21       | 24 | 4.72    | 4.73    | 4.74    | 4.74    | 4.75    | 4.66    | 4.75    | 4.62x                 | 4.60x    |
| dprint-wasm | 0.65       | 24 | 1.54    | 1.56    | 1.56    | 1.56    | 1.56    | 1.54    | 1.56    | 14.1x                 | 14.1x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.2 MB/s, tsv 56.1 MB/s, tsv-wasm 29.4 MB/s, oxfmt 24.1 MB/s, biome-wasm 5.7 MB/s, dprint-wasm 17.5 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 52.13      | 774  | 19.10    | 19.42    | 19.78    | 19.98    | 20.26    | 18.50    | 20.94    | baseline                     | baseline |
| tsv                | 130.07     | 1594 | 7.67     | 7.91     | 8.16     | 8.27     | 8.48     | 7.55     | 8.82     | 2.50x                        | 2.49x    |
| tsv-wasm           | 91.07      | 1107 | 11.00    | 11.14    | 11.24    | 11.41    | 11.69    | 10.86    | 15.50    | 1.75x                        | 1.74x    |
| tsv+locations      | 99.45      | 1488 | 10.04    | 10.21    | 10.27    | 10.33    | 10.58    | 9.70     | 11.16    | 1.91x                        | 1.90x    |
| tsv-wasm+locations | 74.54      | 1113 | 13.40    | 13.53    | 13.63    | 13.70    | 13.98    | 13.11    | 14.42    | 1.43x                        | 1.43x    |
| tsv-wasm-internal  | 152.96     | 2119 | 6.54     | 6.56     | 6.59     | 6.62     | 6.75     | 6.48     | 10.55    | 2.93x                        | 2.92x    |
| postcss            | 45.26      | 633  | 22.07    | 22.21    | 22.39    | 22.54    | 22.81    | 21.82    | 26.21    | 0.87x                        | 0.87x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 40.6 MB/s, tsv 101.2 MB/s, tsv-wasm 70.9 MB/s, tsv+locations 77.4 MB/s, tsv-wasm+locations 58.0 MB/s, tsv-wasm-internal 119.0 MB/s, postcss 35.2 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 1.7x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 0.97       | 24   | 1032.39  | 1041.69  | 1048.07  | 1053.40  | 1054.84  | 980.88   | 1055.02  | baseline              | baseline |
| tsv        | 133.63     | 1811 | 7.47     | 7.54     | 7.59     | 7.62     | 7.79     | 7.42     | 10.31    | 137.7x                | 138.1x   |
| tsv-wasm   | 79.40      | 1052 | 12.58    | 12.69    | 12.75    | 12.80    | 13.04    | 12.49    | 13.81    | 81.8x                 | 82.1x    |
| oxfmt      | 31.55      | 469  | 31.66    | 32.12    | 32.58    | 33.02    | 33.79    | 30.14    | 34.30    | 32.5x                 | 32.6x    |
| biome-wasm | 7.16       | 101  | 140.37   | 142.71   | 143.30   | 144.19   | 144.63   | 135.19   | 146.18   | 7.38x                 | 7.35x    |
| malva-wasm | 14.14      | 196  | 70.70    | 70.96    | 71.37    | 71.63    | 71.96    | 70.17    | 72.25    | 14.6x                 | 14.6x    |

**Files (intersection):** 188

**Throughput:** prettier 0.7 MB/s, tsv 97.7 MB/s, tsv-wasm 58.1 MB/s, oxfmt 23.1 MB/s, biome-wasm 5.2 MB/s, malva-wasm 10.3 MB/s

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
| format svelte (2329f) | **130.8x** prettier, **128.0x** oxfmt |
| format typescript (5699f) | **45.3x** prettier, **2.33x** oxfmt |
| format css (188f) | **137.7x** prettier, **4.24x** oxfmt |
| parse svelte (2331f) | **12.4x** svelte/compiler, **17.0x** rsvelte-parse |
| parse typescript (5698f) | **7.57x** acorn-typescript, **6.67x** oxc-parser, **1.55x** oxc-parser-raw, **0.90x** yuku, **8.63x** swc |
| parse css (192f) | **2.50x** svelte/compiler, **2.87x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **61.3x** prettier, **8.39x** biome-wasm |
| format typescript (5699f) | **23.7x** prettier, **5.13x** biome-wasm, **1.68x** dprint-wasm |
| format css (188f) | **81.8x** prettier, **11.1x** biome-wasm, **5.61x** malva-wasm |
| parse svelte (2331f) | **7.98x** svelte/compiler |
| parse typescript (5698f) | **5.09x** acorn-typescript, **4.65x** oxc-parser-wasm, **0.72x** yuku-wasm |
| parse css (192f) | **1.75x** svelte/compiler, **2.01x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. oxc-parser-raw is the same native parse as oxc-parser and hands JS the identical tree (byte parity graded per file), but crosses the boundary as a shared buffer that a generated JS deserializer builds the objects from instead of a JSON string — oxc’s undocumented `experimentalRawTransfer`. Deserialization is eager and complete before `parseSync` returns, so the row materializes the full tree like tsv’s default rows, by the same kind of transfer: tsv’s rows also cross as a binary buffer (the tape) written straight from the AST and built into objects by a generated decoder, as oxc’s does. Native only, and absent under Bun, where oxc does not support raw transfer. yuku (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to exactly oxc-parser’s length, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.39x, wasm 1.26x | typescript: native 1.38x, wasm 1.25x | css: native 1.31x, wasm 1.22x

## Unstable Rows

2 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| parse/typescript/oxc-parser-raw | 3.5% | 4.0% | -2.6% | 7.1% | 29/35 |
| parse/typescript/acorn-typescript | 3.2% | 3.0% | +0.2% | 7.0% | 21/24 |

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
