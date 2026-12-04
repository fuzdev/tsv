# tsv benchmark results

**Runtime:** node

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · node 26.13.0

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-11-29T04:59:17.377Z — tsv 0.8.1 (3d0f2beb)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@ee37bdf96](https://github.com/fuzdev/corpora/tree/ee37bdf967161ad4a12527e3dc58ba95209ee13f) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (N-API, under Node/Bun) measure the N-API addon's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.9.10, prettier-plugin-svelte@4.1.1, oxc-parser@0.156.0, @oxc-parser/binding-wasm32-wasi@0.142.0, oxfmt@0.75.0, yuku-parser@0.19.0, @biomejs/wasm-bundler@2.6.4, @dprint/typescript@0.96.1, dprint-plugin-malva@0.16.0, dprint-plugin-markup@0.27.6, postcss@8.5.32, @rsvelte/fmt@0.7.25, @rsvelte/vite-plugin-svelte-native@0.3.17 (targets svelte@5.57.1), @swc/core@1.16.21

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.5% apart at the median, 2.5% at the 95th percentile and 12.0% at most (141 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.28       | 23  | 779.99   | 782.18   | 784.93   | 786.56   | 787.73   | 766.60   | 788.00   | baseline                     | baseline |
| tsv                         | 15.73      | 227 | 63.54    | 64.04    | 64.52    | 64.95    | 74.31    | 62.47    | 80.58    | 12.3x                        | 12.3x    |
| tsv-wasm                    | 10.09      | 147 | 99.18    | 99.51    | 99.85    | 100.42   | 100.93   | 97.73    | 100.95   | 7.87x                        | 7.86x    |
| tsv+locations               | 11.51      | 169 | 86.77    | 87.66    | 88.29    | 88.59    | 89.66    | 85.50    | 90.08    | 8.97x                        | 8.99x    |
| tsv-wasm+locations          | 8.01       | 120 | 124.78   | 125.26   | 125.77   | 125.94   | 126.42   | 123.35   | 126.48   | 6.25x                        | 6.25x    |
| tsv-internal                | 46.22      | 619 | 21.63    | 21.71    | 21.93    | 22.11    | 22.44    | 21.46    | 22.87    | 36.0x                        | 36.1x    |
| tsv-wasm-internal           | 23.34      | 306 | 42.94    | 43.07    | 43.40    | 43.60    | 43.82    | 42.38    | 44.16    | 18.2x                        | 18.2x    |
| rsvelte-parse               | 0.93       | 22  | 1074.58  | 1075.45  | 1077.54  | 1080.51  | 1083.74  | 1067.95  | 1084.57  | 0.73x                        | 0.73x    |
| rsvelte-parse-skip-expr-loc | 1.59       | 24  | 627.62   | 628.01   | 628.40   | 628.47   | 628.96   | 625.38   | 629.10   | 1.24x                        | 1.24x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 5.6 MB/s, tsv 68.9 MB/s, tsv-wasm 44.2 MB/s, tsv+locations 50.4 MB/s, tsv-wasm+locations 35.1 MB/s, tsv-internal 202.5 MB/s, tsv-wasm-internal 102.2 MB/s, rsvelte-parse 4.1 MB/s, rsvelte-parse-skip-expr-loc 7.0 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.9x tsv-internal, tsv-wasm 2.3x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.09       | 24  | 11.11   | 11.17   | 11.22   | 11.24   | 11.24   | 11.03   | 11.24   | baseline              | baseline |
| tsv        | 11.90      | 165 | 0.08    | 0.08    | 0.08    | 0.09    | 0.09    | 0.08    | 0.09    | 132.4x                | 132.2x   |
| tsv-wasm   | 5.48       | 83  | 0.18    | 0.18    | 0.19    | 0.19    | 0.19    | 0.18    | 0.19    | 61.0x                 | 61.1x    |
| oxfmt      | 0.09       | 24  | 11.00   | 11.04   | 11.06   | 11.09   | 11.12   | 10.87   | 11.13   | 1.01x                 | 1.01x    |
| biome-wasm | 0.53       | 24  | 1.88    | 1.88    | 1.89    | 1.89    | 1.89    | 1.86    | 1.89    | 5.93x                 | 5.92x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.4 MB/s, tsv 52.1 MB/s, tsv-wasm 24.0 MB/s, oxfmt 0.4 MB/s, biome-wasm 2.3 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2267/2331 (97%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.46       | 24  | 2149.56  | 2158.05  | 2163.63  | 2165.28  | 2168.55  | 2137.91  | 2169.50  | baseline                      | baseline |
| tsv                | 3.39       | 52  | 294.84   | 295.66   | 296.74   | 297.04   | 297.60   | 291.00   | 297.74   | 7.30x                         | 7.29x    |
| tsv-wasm           | 2.29       | 36  | 439.44   | 440.18   | 441.10   | 441.27   | 441.72   | 428.98   | 441.95   | 4.93x                         | 4.89x    |
| tsv+locations      | 2.48       | 39  | 404.00   | 405.79   | 406.85   | 407.04   | 407.46   | 398.85   | 407.60   | 5.33x                         | 5.32x    |
| tsv-wasm+locations | 1.84       | 30  | 544.78   | 548.20   | 549.76   | 550.42   | 551.61   | 537.67   | 551.94   | 3.95x                         | 3.95x    |
| tsv-internal       | 8.42       | 129 | 118.71   | 119.03   | 119.40   | 119.51   | 119.68   | 117.68   | 120.12   | 18.1x                         | 18.1x    |
| tsv-wasm-internal  | 4.56       | 69  | 217.58   | 223.97   | 224.72   | 224.98   | 225.74   | 215.42   | 225.92   | 9.80x                         | 9.88x    |
| oxc-parser         | 0.52       | 24  | 1906.62  | 1911.66  | 1915.39  | 1915.98  | 1921.25  | 1893.73  | 1922.81  | 1.13x                         | 1.13x    |
| oxc-parser-wasm    | 0.48       | 24  | 2065.35  | 2092.33  | 2096.25  | 2096.91  | 2097.12  | 2036.30  | 2097.15  | 1.04x                         | 1.04x    |
| oxc-parser-raw     | 1.94       | 29  | 513.85   | 536.14   | 550.33   | 553.76   | 556.93   | 480.00   | 557.09   | 4.17x                         | 4.18x    |
| yuku-parser        | 1.81       | 23  | 552.92   | 560.90   | 574.93   | 595.60   | 606.53   | 537.41   | 609.40   | 3.89x                         | 3.89x    |
| yuku-parser-wasm   | 2.39       | 35  | 419.02   | 422.04   | 424.69   | 433.17   | 458.91   | 406.96   | 461.22   | 5.14x                         | 5.13x    |
| swc                | 0.40       | 24  | 2497.25  | 2507.74  | 2514.15  | 2515.85  | 2520.03  | 2473.31  | 2521.23  | 0.86x                         | 0.86x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 12.5 MB/s, tsv 91.6 MB/s, tsv-wasm 61.8 MB/s, tsv+locations 66.8 MB/s, tsv-wasm+locations 49.5 MB/s, tsv-internal 227.2 MB/s, tsv-wasm-internal 123.0 MB/s, oxc-parser 14.2 MB/s, oxc-parser-wasm 13.0 MB/s, oxc-parser-raw 52.3 MB/s, yuku-parser 48.8 MB/s, yuku-parser-wasm 64.4 MB/s, swc 10.8 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-internal 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), oxc-parser-raw 5700/5700 (100%), yuku-parser 5700/5700 (100%), yuku-parser-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.5x tsv-internal, tsv-wasm 2.0x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.04       | 23 | 23.44   | 23.55   | 23.61   | 23.69   | 23.72   | 22.92   | 23.73   | baseline              | baseline |
| tsv         | 2.12       | 33 | 0.47    | 0.47    | 0.47    | 0.47    | 0.47    | 0.47    | 0.48    | 49.5x                 | 49.6x    |
| tsv-wasm    | 1.10       | 23 | 0.91    | 0.92    | 0.92    | 0.92    | 0.92    | 0.90    | 0.92    | 25.6x                 | 25.6x    |
| oxfmt       | 0.85       | 22 | 1.17    | 1.18    | 1.18    | 1.19    | 1.19    | 1.14    | 1.20    | 20.0x                 | 20.1x    |
| biome-wasm  | 0.15       | 23 | 6.77    | 6.80    | 6.81    | 6.84    | 6.89    | 6.72    | 6.90    | 3.45x                 | 3.46x    |
| dprint-wasm | 0.20       | 24 | 4.93    | 4.94    | 4.94    | 4.95    | 4.96    | 4.92    | 4.96    | 4.74x                 | 4.75x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.2 MB/s, tsv 57.1 MB/s, tsv-wasm 29.6 MB/s, oxfmt 23.1 MB/s, biome-wasm 4.0 MB/s, dprint-wasm 5.5 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 52.61      | 767  | 18.93    | 19.24    | 19.59    | 19.86    | 20.25    | 18.36    | 20.92    | baseline                     | baseline |
| tsv                | 128.62     | 1450 | 7.80     | 7.99     | 8.28     | 8.41     | 8.58     | 7.64     | 8.95     | 2.44x                        | 2.43x    |
| tsv-wasm           | 88.27      | 1185 | 11.31    | 11.45    | 11.57    | 11.73    | 11.97    | 11.15    | 12.20    | 1.68x                        | 1.67x    |
| tsv+locations      | 98.33      | 1470 | 10.16    | 10.30    | 10.42    | 10.47    | 10.76    | 9.83     | 11.14    | 1.87x                        | 1.86x    |
| tsv-wasm+locations | 72.54      | 1083 | 13.78    | 13.91    | 14.09    | 14.15    | 14.39    | 13.44    | 15.14    | 1.38x                        | 1.37x    |
| tsv-internal       | 255.82     | 3484 | 3.91     | 3.92     | 3.94     | 3.96     | 4.03     | 3.88     | 4.22     | 4.86x                        | 4.84x    |
| tsv-wasm-internal  | 147.54     | 1970 | 6.78     | 6.79     | 6.84     | 6.87     | 6.97     | 6.74     | 7.15     | 2.80x                        | 2.79x    |
| postcss            | 44.81      | 593  | 22.35    | 22.57    | 23.14    | 23.31    | 23.59    | 21.81    | 23.98    | 0.85x                        | 0.85x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 40.9 MB/s, tsv 100.1 MB/s, tsv-wasm 68.7 MB/s, tsv+locations 76.5 MB/s, tsv-wasm+locations 56.4 MB/s, tsv-internal 199.0 MB/s, tsv-wasm-internal 114.8 MB/s, postcss 34.9 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.0x tsv-internal, tsv-wasm 1.7x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 0.97       | 24   | 1028.07  | 1045.53  | 1053.21  | 1060.82  | 1066.08  | 1004.30  | 1067.26  | baseline              | baseline |
| tsv        | 136.26     | 1811 | 7.34     | 7.37     | 7.44     | 7.49     | 7.62     | 7.26     | 7.88     | 140.6x                | 140.0x   |
| tsv-wasm   | 79.96      | 986  | 12.52    | 12.57    | 12.69    | 12.75    | 12.96    | 12.41    | 13.20    | 82.5x                 | 82.1x    |
| oxfmt      | 29.01      | 435  | 34.41    | 34.97    | 35.53    | 35.88    | 36.71    | 32.54    | 37.78    | 29.9x                 | 29.9x    |
| biome-wasm | 6.53       | 93   | 153.50   | 154.81   | 155.58   | 156.31   | 157.84   | 149.85   | 158.60   | 6.74x                 | 6.70x    |
| malva-wasm | 14.07      | 181  | 71.14    | 71.33    | 71.89    | 72.10    | 72.67    | 70.70    | 73.00    | 14.5x                 | 14.5x    |

**Files (intersection):** 188

**Throughput:** prettier 0.7 MB/s, tsv 99.6 MB/s, tsv-wasm 58.5 MB/s, oxfmt 21.2 MB/s, biome-wasm 4.8 MB/s, malva-wasm 10.3 MB/s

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
| format svelte (2329f) | **132.4x** prettier, **130.9x** oxfmt |
| format typescript (5699f) | **49.5x** prettier, **2.47x** oxfmt |
| format css (188f) | **140.6x** prettier, **4.70x** oxfmt |
| parse svelte (2331f) | **12.3x** svelte/compiler, **16.9x** rsvelte-parse |
| parse typescript (5698f) | **7.30x** acorn-typescript, **6.47x** oxc-parser, **1.75x** oxc-parser-raw, **1.88x** yuku-parser, **8.47x** swc |
| parse css (192f) | **2.44x** svelte/compiler, **2.87x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **61.0x** prettier, **10.3x** biome-wasm |
| format typescript (5699f) | **25.6x** prettier, **7.42x** biome-wasm, **5.41x** dprint-wasm |
| format css (188f) | **82.5x** prettier, **12.2x** biome-wasm, **5.68x** malva-wasm |
| parse svelte (2331f) | **7.87x** svelte/compiler |
| parse typescript (5698f) | **4.93x** acorn-typescript, **4.74x** oxc-parser-wasm, **0.96x** yuku-parser-wasm |
| parse css (192f) | **1.68x** svelte/compiler, **1.97x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. oxc-parser-raw is the same native parse as oxc-parser and hands JS the identical tree (byte parity graded per file), but crosses the boundary as a shared buffer that a generated JS deserializer builds the objects from instead of a JSON string — oxc’s undocumented `experimentalRawTransfer`. Deserialization is eager and complete before `parseSync` returns, so the row materializes the full tree like tsv’s default rows, by the same kind of transfer: tsv’s rows also cross as a binary buffer (the tape) written straight from the AST and built into objects by a generated decoder, as oxc’s does. Native only, and absent under Bun, where oxc does not support raw transfer. yuku-parser (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to within 3 bytes of oxc-parser, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.37x, wasm 1.26x | typescript: native 1.37x, wasm 1.25x | css: native 1.31x, wasm 1.22x

## Unstable Rows

1 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| parse/typescript/oxc-parser-raw | 5.0% | 4.8% | +2.4% | 12.0% | 29/31 |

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
