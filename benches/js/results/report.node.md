# tsv benchmark results

**Runtime:** node

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · node 26.13.0

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-12-05T01:38:49.368Z — tsv 0.9.0 (44fc1b57)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@e6e8f9111](https://github.com/fuzdev/corpora/tree/e6e8f911158039b162644eaee44f79b14e287749) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (N-API, under Node/Bun) measure the N-API addon's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.9.10, prettier-plugin-svelte@4.1.1, oxc-parser@0.161.0, @oxc-parser/binding-wasm32-wasi@0.142.0, oxfmt@0.81.0, yuku-parser@0.19.0, @biomejs/wasm-bundler@2.6.10, @dprint/typescript@0.103.4, dprint-plugin-malva@0.16.1, dprint-plugin-markup@0.28.0, postcss@8.5.34, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.22

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.4% apart at the median, 1.9% at the 95th percentile and 10.4% at most (132 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.30       | 24  | 772.15   | 777.46   | 778.43   | 781.59   | 787.70   | 759.33   | 789.36   | baseline                     | baseline |
| tsv                         | 15.87      | 227 | 62.92    | 63.37    | 63.97    | 64.34    | 72.95    | 62.04    | 76.53    | 12.3x                        | 12.3x    |
| tsv-wasm                    | 10.26      | 152 | 97.29    | 98.14    | 98.54    | 98.84    | 99.18    | 96.12    | 99.79    | 7.92x                        | 7.94x    |
| tsv+locations               | 11.58      | 154 | 86.42    | 87.08    | 87.75    | 88.07    | 88.57    | 85.21    | 90.76    | 8.94x                        | 8.93x    |
| tsv-wasm+locations          | 8.13       | 122 | 122.96   | 123.52   | 123.87   | 124.14   | 124.67   | 121.77   | 124.78   | 6.28x                        | 6.28x    |
| tsv-wasm-internal           | 24.02      | 329 | 41.63    | 41.79    | 42.08    | 42.29    | 42.77    | 41.25    | 46.09    | 18.5x                        | 18.5x    |
| rsvelte-parse               | 0.95       | 23  | 1055.62  | 1061.57  | 1062.85  | 1063.55  | 1063.95  | 1049.39  | 1064.03  | 0.73x                        | 0.73x    |
| rsvelte-parse-skip-expr-loc | 1.61       | 23  | 622.39   | 623.86   | 624.74   | 625.11   | 626.31   | 619.72   | 626.68   | 1.24x                        | 1.24x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 5.7 MB/s, tsv 69.5 MB/s, tsv-wasm 44.9 MB/s, tsv+locations 50.7 MB/s, tsv-wasm+locations 35.6 MB/s, tsv-wasm-internal 105.3 MB/s, rsvelte-parse 4.1 MB/s, rsvelte-parse-skip-expr-loc 7.0 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.3x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.09       | 24  | 11.06   | 11.16   | 11.21   | 11.21   | 11.24   | 10.91   | 11.24   | baseline              | baseline |
| tsv        | 11.82      | 164 | 0.08    | 0.08    | 0.09    | 0.09    | 0.09    | 0.08    | 0.09    | 130.8x                | 130.7x   |
| tsv-wasm   | 5.54       | 84  | 0.18    | 0.18    | 0.18    | 0.18    | 0.18    | 0.18    | 0.18    | 61.3x                 | 61.2x    |
| oxfmt      | 0.09       | 23  | 10.94   | 11.01   | 11.05   | 11.07   | 11.09   | 10.85   | 11.09   | 1.01x                 | 1.01x    |
| biome-wasm | 0.66       | 22  | 1.52    | 1.52    | 1.53    | 1.53    | 1.55    | 1.51    | 1.56    | 7.29x                 | 7.29x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.4 MB/s, tsv 51.7 MB/s, tsv-wasm 24.2 MB/s, oxfmt 0.4 MB/s, biome-wasm 2.9 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2313/2331 (99%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n  | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | -- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.46       | 24 | 2162.37  | 2179.07  | 2182.52  | 2190.61  | 2192.45  | 2138.33  | 2192.58  | baseline                      | baseline |
| tsv                | 3.44       | 51 | 290.71   | 291.85   | 292.63   | 293.03   | 295.56   | 288.50   | 296.39   | 7.44x                         | 7.44x    |
| tsv-wasm           | 2.33       | 36 | 429.07   | 429.87   | 430.57   | 430.93   | 431.25   | 427.77   | 431.37   | 5.04x                         | 5.04x    |
| tsv+locations      | 2.51       | 38 | 399.25   | 400.44   | 400.81   | 401.44   | 402.65   | 395.72   | 403.37   | 5.42x                         | 5.42x    |
| tsv-wasm+locations | 1.85       | 27 | 541.06   | 543.03   | 544.03   | 545.29   | 546.72   | 537.36   | 546.91   | 4.00x                         | 4.00x    |
| tsv-wasm-internal  | 4.69       | 72 | 213.09   | 213.72   | 214.13   | 214.75   | 215.20   | 211.91   | 215.27   | 10.2x                         | 10.1x    |
| oxc-parser         | 0.51       | 22 | 1949.13  | 1956.87  | 1967.39  | 1975.00  | 1979.69  | 1936.77  | 1980.80  | 1.11x                         | 1.11x    |
| oxc-parser-wasm    | 0.48       | 24 | 2071.43  | 2074.51  | 2077.14  | 2077.66  | 2078.75  | 2043.47  | 2079.04  | 1.05x                         | 1.04x    |
| oxc-parser-raw     | 2.21       | 29 | 459.69   | 473.50   | 489.14   | 491.40   | 492.27   | 429.38   | 492.35   | 4.78x                         | 4.70x    |
| yuku-parser        | 1.79       | 25 | 558.96   | 563.25   | 566.49   | 570.77   | 594.08   | 552.35   | 601.75   | 3.87x                         | 3.87x    |
| yuku-parser-wasm   | 2.35       | 35 | 425.65   | 428.79   | 435.99   | 436.59   | 458.89   | 412.81   | 470.89   | 5.09x                         | 5.08x    |
| swc                | 0.41       | 24 | 2414.29  | 2420.89  | 2429.49  | 2431.97  | 2433.65  | 2407.23  | 2434.03  | 0.90x                         | 0.90x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 12.5 MB/s, tsv 92.8 MB/s, tsv-wasm 62.9 MB/s, tsv+locations 67.6 MB/s, tsv-wasm+locations 49.8 MB/s, tsv-wasm-internal 126.5 MB/s, oxc-parser 13.8 MB/s, oxc-parser-wasm 13.1 MB/s, oxc-parser-raw 59.6 MB/s, yuku-parser 48.2 MB/s, yuku-parser-wasm 63.4 MB/s, swc 11.2 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), oxc-parser-raw 5700/5700 (100%), yuku-parser 5700/5700 (100%), yuku-parser-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 2.0x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.04       | 24 | 22.59   | 22.87   | 23.04   | 23.16   | 23.25   | 22.32   | 23.27   | baseline              | baseline |
| tsv         | 2.11       | 33 | 0.47    | 0.47    | 0.48    | 0.48    | 0.48    | 0.47    | 0.48    | 47.9x                 | 47.7x    |
| tsv-wasm    | 1.11       | 24 | 0.90    | 0.90    | 0.90    | 0.90    | 0.90    | 0.90    | 0.90    | 25.2x                 | 25.1x    |
| oxfmt       | 0.90       | 23 | 1.12    | 1.13    | 1.13    | 1.14    | 1.14    | 1.10    | 1.14    | 20.3x                 | 20.2x    |
| biome-wasm  | 0.21       | 24 | 4.73    | 4.74    | 4.75    | 4.75    | 4.75    | 4.70    | 4.75    | 4.79x                 | 4.77x    |
| dprint-wasm | 0.64       | 22 | 1.56    | 1.56    | 1.56    | 1.57    | 1.57    | 1.55    | 1.57    | 14.5x                 | 14.5x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.2 MB/s, tsv 57.0 MB/s, tsv-wasm 30.0 MB/s, oxfmt 24.2 MB/s, biome-wasm 5.7 MB/s, dprint-wasm 17.3 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 51.63      | 761  | 19.31    | 19.64    | 19.96    | 20.16    | 20.47    | 18.69    | 20.86    | baseline                     | baseline |
| tsv                | 129.90     | 1467 | 7.69     | 7.97     | 8.20     | 8.32     | 8.54     | 7.59     | 8.89     | 2.52x                        | 2.51x    |
| tsv-wasm           | 90.91      | 1121 | 11.02    | 11.15    | 11.33    | 11.42    | 11.74    | 10.81    | 12.39    | 1.76x                        | 1.75x    |
| tsv+locations      | 98.97      | 1480 | 10.08    | 10.27    | 10.33    | 10.39    | 10.67    | 9.74     | 11.11    | 1.92x                        | 1.91x    |
| tsv-wasm+locations | 74.34      | 1103 | 13.48    | 13.57    | 13.65    | 13.73    | 14.13    | 13.15    | 14.54    | 1.44x                        | 1.43x    |
| tsv-wasm-internal  | 153.14     | 2085 | 6.54     | 6.55     | 6.58     | 6.61     | 6.74     | 6.47     | 6.89     | 2.97x                        | 2.95x    |
| postcss            | 45.19      | 629  | 22.09    | 22.29    | 22.39    | 22.49    | 22.87    | 21.89    | 26.60    | 0.88x                        | 0.87x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 40.2 MB/s, tsv 101.1 MB/s, tsv-wasm 70.7 MB/s, tsv+locations 77.0 MB/s, tsv-wasm+locations 57.8 MB/s, tsv-wasm-internal 119.1 MB/s, postcss 35.2 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv-wasm 1.7x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 0.94       | 21   | 1061.64  | 1066.36  | 1075.43  | 1079.82  | 1085.61  | 1041.76  | 1087.22  | baseline              | baseline |
| tsv        | 135.50     | 1853 | 7.37     | 7.43     | 7.48     | 7.53     | 7.72     | 7.30     | 8.02     | 143.9x                | 144.0x   |
| tsv-wasm   | 80.82      | 958  | 12.38    | 12.48    | 12.57    | 12.62    | 12.97    | 12.26    | 13.13    | 85.8x                 | 85.7x    |
| oxfmt      | 30.87      | 456  | 32.48    | 32.80    | 33.20    | 33.64    | 34.61    | 30.52    | 35.18    | 32.8x                 | 32.7x    |
| biome-wasm | 7.16       | 102  | 140.06   | 142.56   | 143.28   | 143.66   | 144.74   | 135.24   | 145.15   | 7.60x                 | 7.58x    |
| malva-wasm | 14.11      | 203  | 70.81    | 71.08    | 71.43    | 71.61    | 71.80    | 70.39    | 72.12    | 15.0x                 | 15.0x    |

**Files (intersection):** 188

**Throughput:** prettier 0.7 MB/s, tsv 99.1 MB/s, tsv-wasm 59.1 MB/s, oxfmt 22.6 MB/s, biome-wasm 5.2 MB/s, malva-wasm 10.3 MB/s

**Coverage:** prettier 192/192 (100%), tsv 192/192 (100%), tsv-wasm 192/192 (100%), oxfmt 192/192 (100%), biome-wasm 189/192 (98%), malva-wasm 191/192 (99%)

**Omitted from every row's timed set:** 4 of 192 files, 6.0% of the group's bytes (2.1% of its files) — by row: biome-wasm 3 (1 tool_limit, 2 harvest_artifact); malva-wasm 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

_Note: every `Nx` is speedup form — values > 1 mean self is faster. File counts come from the per-group `Files (intersection):` / `Coverage:` lines and the Comparisons table row labels._

## Binary Sizes

| Binary | Size | of which JS | Gzipped | vs tsv | vs tsv (gz) |
| --- | ---: | ---: | ---: | ---: | ---: |
| tsv-format-wasm | 3.0 MB | 14.6 KB | 1.2 MB | 0.9x | 0.9x |
| tsv-parse-wasm | 1.3 MB | 193.8 KB | 473.7 KB | 0.4x | 0.4x |
| tsv-wasm | 3.5 MB | 203.0 KB | 1.3 MB | — | — |
| biome (wasm) | 65.8 MB | 12.8 KB | 18.1 MB | 18.8x | 14.0x |
| dprint (wasm) | 3.7 MB | 13.7 KB | 1.1 MB | 1.0x | 0.8x |
| oxc-parser (wasm) | 1.7 MB | 239.5 KB | 538.4 KB | 0.5x | 0.4x |
| yuku-parser (wasm) | 753.4 KB | 34.7 KB | 218.5 KB | 0.2x | 0.2x |
| malva (wasm) | 1.5 MB | — | 383.9 KB | 0.4x | 0.3x |
| markup_fmt (wasm) | 2.0 MB | — | 568.1 KB | 0.6x | 0.4x |
| tsv (ffi) | 5.4 MB | — | 2.7 MB | 1.0x | 1.0x |
| tsv format (ffi) | 4.0 MB | — | 1.9 MB | 0.7x | 0.7x |
| tsv parse (ffi) | 2.1 MB | — | 932.5 KB | 0.4x | 0.3x |
| tsv (napi) | 5.7 MB | 191.9 KB | 2.8 MB | — | — |
| oxc-parser+oxfmt (napi) | 20.2 MB | 7.6 MB | 7.5 MB | 3.5x | 2.7x |
| oxc-parser (napi) | 2.8 MB | 25.7 KB | 1.2 MB | 0.5x | 0.4x |
| oxfmt (napi) | 17.3 MB | 7.5 MB | 6.3 MB | 3.0x | 2.3x |
| yuku-parser (napi) | 726.8 KB | 34.5 KB | 296.7 KB | 0.1x | 0.1x |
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
| format svelte (2329f) | **130.8x** prettier, **129.6x** oxfmt |
| format typescript (5699f) | **47.9x** prettier, **2.36x** oxfmt |
| format css (188f) | **143.9x** prettier, **4.39x** oxfmt |
| parse svelte (2331f) | **12.3x** svelte/compiler, **16.8x** rsvelte-parse |
| parse typescript (5698f) | **7.44x** acorn-typescript, **6.71x** oxc-parser, **1.56x** oxc-parser-raw, **1.92x** yuku-parser, **8.31x** swc |
| parse css (192f) | **2.52x** svelte/compiler, **2.87x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **61.3x** prettier, **8.41x** biome-wasm |
| format typescript (5699f) | **25.2x** prettier, **5.26x** biome-wasm, **1.73x** dprint-wasm |
| format css (188f) | **85.8x** prettier, **11.3x** biome-wasm, **5.73x** malva-wasm |
| parse svelte (2331f) | **7.92x** svelte/compiler |
| parse typescript (5698f) | **5.04x** acorn-typescript, **4.81x** oxc-parser-wasm, **0.99x** yuku-parser-wasm |
| parse css (192f) | **1.76x** svelte/compiler, **2.01x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. oxc-parser-raw is the same native parse as oxc-parser and hands JS the identical tree (byte parity graded per file), but crosses the boundary as a shared buffer that a generated JS deserializer builds the objects from instead of a JSON string — oxc’s undocumented `experimentalRawTransfer`. Deserialization is eager and complete before `parseSync` returns, so the row materializes the full tree like tsv’s default rows, by the same kind of transfer: tsv’s rows also cross as a binary buffer (the tape) written straight from the AST and built into objects by a generated decoder, as oxc’s does. Native only, and absent under Bun, where oxc does not support raw transfer. yuku-parser (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to within 3 bytes of oxc-parser, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.37x, wasm 1.26x | typescript: native 1.37x, wasm 1.26x | css: native 1.31x, wasm 1.22x

## Unstable Rows

1 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| parse/typescript/oxc-parser-raw | 5.3% | 4.8% | +3.2% | 10.4% | 29/35 |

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
