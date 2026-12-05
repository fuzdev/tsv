# tsv benchmark results

**Runtime:** deno

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · deno 2.9.8

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-12-05T00:43:42.315Z — tsv 0.9.0 (44fc1b57)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@e6e8f9111](https://github.com/fuzdev/corpora/tree/e6e8f911158039b162644eaee44f79b14e287749) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (FFI, under Deno) measure the FFI library's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The FFI library's profile is its own: the library itself, in process under Deno through the bench’s own FFI wrapper — every export on every file: the JSON parse, the tape route (the tape export and its decode), parse_internal and format. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.9.10, prettier-plugin-svelte@4.1.1, oxc-parser@0.161.0, @oxc-parser/binding-wasm32-wasi@0.142.0, oxfmt@0.81.0, yuku-parser@0.19.0, @biomejs/wasm-bundler@2.6.10, @dprint/typescript@0.103.4, dprint-plugin-malva@0.16.1, dprint-plugin-markup@0.28.0, postcss@8.5.34, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.22

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.6% apart at the median, 2.1% at the 95th percentile and 4.7% at most (141 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.44       | 24  | 694.84   | 699.55   | 706.99   | 708.21   | 715.86   | 682.60   | 718.14   | baseline                     | baseline |
| tsv                         | 16.52      | 240 | 60.42    | 60.84    | 61.37    | 61.75    | 70.26    | 59.60    | 76.37    | 11.5x                        | 11.5x    |
| tsv-wasm                    | 8.97       | 136 | 111.53   | 111.97   | 112.62   | 113.12   | 113.44   | 109.84   | 113.66   | 6.24x                        | 6.23x    |
| tsv+locations               | 11.99      | 181 | 83.38    | 83.82    | 84.17    | 84.37    | 84.78    | 82.33    | 85.08    | 8.33x                        | 8.33x    |
| tsv-wasm+locations          | 7.31       | 107 | 136.92   | 137.44   | 138.40   | 138.68   | 141.15   | 135.23   | 141.59   | 5.08x                        | 5.07x    |
| tsv-internal                | 43.21      | 593 | 23.12    | 23.28    | 23.50    | 23.68    | 24.06    | 22.89    | 24.39    | 30.0x                        | 30.1x    |
| tsv-wasm-internal           | 20.15      | 267 | 49.68    | 49.82    | 50.18    | 50.43    | 50.78    | 49.20    | 51.68    | 14.0x                        | 14.0x    |
| rsvelte-parse               | 0.96       | 23  | 1039.15  | 1040.04  | 1042.79  | 1043.48  | 1044.50  | 1035.46  | 1044.78  | 0.67x                        | 0.67x    |
| rsvelte-parse-skip-expr-loc | 1.63       | 27  | 613.60   | 614.32   | 615.81   | 616.14   | 618.43   | 608.87   | 619.23   | 1.13x                        | 1.13x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 6.3 MB/s, tsv 72.4 MB/s, tsv-wasm 39.3 MB/s, tsv+locations 52.5 MB/s, tsv-wasm+locations 32.0 MB/s, tsv-internal 189.3 MB/s, tsv-wasm-internal 88.3 MB/s, rsvelte-parse 4.2 MB/s, rsvelte-parse-skip-expr-loc 7.1 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.6x tsv-internal, tsv-wasm 2.2x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.09       | 24  | 10.52   | 10.64   | 10.70   | 10.73   | 10.82   | 10.36   | 10.84   | baseline              | baseline |
| tsv        | 11.54      | 170 | 0.09    | 0.09    | 0.09    | 0.09    | 0.09    | 0.09    | 0.09    | 121.5x                | 121.6x   |
| tsv-wasm   | 4.79       | 73  | 0.21    | 0.21    | 0.21    | 0.21    | 0.21    | 0.21    | 0.21    | 50.4x                 | 50.4x    |
| oxfmt      | 0.09       | 24  | 10.67   | 10.70   | 10.73   | 10.77   | 10.78   | 10.52   | 10.78   | 0.99x                 | 0.99x    |
| biome-wasm | 0.60       | 24  | 1.67    | 1.68    | 1.68    | 1.69    | 1.69    | 1.65    | 1.69    | 6.31x                 | 6.30x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.4 MB/s, tsv 50.5 MB/s, tsv-wasm 21.0 MB/s, oxfmt 0.4 MB/s, biome-wasm 2.6 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2313/2331 (99%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.58       | 22  | 1711.52  | 1716.06  | 1718.55  | 1719.85  | 1720.92  | 1700.94  | 1721.19  | baseline                      | baseline |
| tsv                | 3.58       | 53  | 279.75   | 280.63   | 281.27   | 281.65   | 283.95   | 277.37   | 285.70   | 6.12x                         | 6.12x    |
| tsv-wasm           | 2.02       | 33  | 495.61   | 497.91   | 499.32   | 500.73   | 502.55   | 491.79   | 502.78   | 3.45x                         | 3.45x    |
| tsv+locations      | 2.60       | 40  | 384.87   | 386.30   | 387.58   | 388.20   | 388.45   | 380.19   | 388.57   | 4.45x                         | 4.45x    |
| tsv-wasm+locations | 1.66       | 27  | 603.07   | 605.19   | 605.97   | 606.01   | 606.96   | 598.27   | 607.29   | 2.84x                         | 2.84x    |
| tsv-internal       | 8.42       | 128 | 118.49   | 119.64   | 120.14   | 120.48   | 120.93   | 116.83   | 121.37   | 14.4x                         | 14.4x    |
| tsv-wasm-internal  | 3.95       | 60  | 254.07   | 254.81   | 255.55   | 255.84   | 256.21   | 250.10   | 256.28   | 6.75x                         | 6.74x    |
| oxc-parser         | 0.51       | 24  | 1949.44  | 1957.99  | 1968.30  | 1971.29  | 1975.16  | 1930.30  | 1976.29  | 0.88x                         | 0.88x    |
| oxc-parser-wasm    | 0.47       | 22  | 2120.41  | 2134.63  | 2143.24  | 2143.72  | 2145.44  | 2109.73  | 2145.94  | 0.81x                         | 0.81x    |
| oxc-parser-raw     | 2.13       | 33  | 470.61   | 482.09   | 487.76   | 489.85   | 491.02   | 450.16   | 491.22   | 3.64x                         | 3.64x    |
| yuku-parser        | 1.45       | 16  | 690.18   | 695.07   | 696.87   | 697.12   | 698.32   | 639.92   | 698.66   | 2.48x                         | 2.48x    |
| yuku-parser-wasm   | 1.73       | 22  | 586.15   | 591.38   | 596.56   | 599.49   | 600.90   | 534.40   | 601.14   | 2.96x                         | 2.92x    |
| swc                | 0.43       | 23  | 2352.15  | 2361.22  | 2364.09  | 2369.07  | 2371.80  | 2332.31  | 2372.36  | 0.73x                         | 0.73x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 15.8 MB/s, tsv 96.5 MB/s, tsv-wasm 54.4 MB/s, tsv+locations 70.1 MB/s, tsv-wasm+locations 44.7 MB/s, tsv-internal 227.2 MB/s, tsv-wasm-internal 106.5 MB/s, oxc-parser 13.8 MB/s, oxc-parser-wasm 12.7 MB/s, oxc-parser-raw 57.3 MB/s, yuku-parser 39.1 MB/s, yuku-parser-wasm 46.7 MB/s, swc 11.5 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-internal 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), oxc-parser-raw 5700/5700 (100%), yuku-parser 5700/5700 (100%), yuku-parser-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.4x tsv-internal, tsv-wasm 2.0x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.05       | 24 | 20.93   | 21.09   | 21.20   | 21.27   | 21.28   | 20.59   | 21.28   | baseline              | baseline |
| tsv         | 2.13       | 33 | 0.47    | 0.47    | 0.47    | 0.47    | 0.47    | 0.47    | 0.47    | 44.6x                 | 44.6x    |
| tsv-wasm    | 0.94       | 24 | 1.06    | 1.07    | 1.07    | 1.07    | 1.08    | 1.05    | 1.08    | 19.7x                 | 19.8x    |
| oxfmt       | 0.89       | 24 | 1.13    | 1.14    | 1.14    | 1.14    | 1.15    | 1.10    | 1.15    | 18.6x                 | 18.6x    |
| biome-wasm  | 0.19       | 23 | 5.33    | 5.35    | 5.36    | 5.37    | 5.38    | 5.27    | 5.38    | 3.93x                 | 3.92x    |
| dprint-wasm | 0.54       | 22 | 1.85    | 1.85    | 1.85    | 1.85    | 1.85    | 1.83    | 1.85    | 11.4x                 | 11.3x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.3 MB/s, tsv 57.5 MB/s, tsv-wasm 25.5 MB/s, oxfmt 24.0 MB/s, biome-wasm 5.1 MB/s, dprint-wasm 14.7 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 51.17      | 764  | 19.45    | 19.86    | 20.15    | 20.33    | 20.73    | 18.76    | 21.94    | baseline                     | baseline |
| tsv                | 136.64     | 1693 | 7.31     | 7.43     | 7.56     | 7.69     | 7.94     | 7.22     | 9.62     | 2.67x                        | 2.66x    |
| tsv-wasm           | 75.47      | 1013 | 13.27    | 13.39    | 13.58    | 13.68    | 14.07    | 13.00    | 17.38    | 1.48x                        | 1.47x    |
| tsv+locations      | 102.51     | 1444 | 9.73     | 9.87     | 10.37    | 10.52    | 10.83    | 9.41     | 14.63    | 2.00x                        | 2.00x    |
| tsv-wasm+locations | 64.55      | 954  | 15.47    | 15.61    | 15.73    | 15.86    | 16.24    | 15.20    | 16.52    | 1.26x                        | 1.26x    |
| tsv-internal       | 259.57     | 3533 | 3.85     | 3.88     | 3.90     | 3.94     | 4.03     | 3.80     | 7.86     | 5.07x                        | 5.05x    |
| tsv-wasm-internal  | 125.15     | 1733 | 8.00     | 8.02     | 8.06     | 8.11     | 8.27     | 7.87     | 9.58     | 2.45x                        | 2.43x    |
| postcss            | 46.06      | 609  | 21.68    | 21.90    | 22.08    | 22.25    | 22.70    | 21.45    | 23.68    | 0.90x                        | 0.90x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 39.8 MB/s, tsv 106.3 MB/s, tsv-wasm 58.7 MB/s, tsv+locations 79.7 MB/s, tsv-wasm+locations 50.2 MB/s, tsv-internal 201.9 MB/s, tsv-wasm-internal 97.4 MB/s, postcss 35.8 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 1.9x tsv-internal, tsv-wasm 1.7x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 1.00       | 24   | 1006.30  | 1018.83  | 1029.08  | 1032.33  | 1033.35  | 965.02   | 1033.49  | baseline              | baseline |
| tsv        | 136.80     | 1847 | 7.30     | 7.36     | 7.43     | 7.49     | 7.65     | 7.24     | 10.52    | 137.3x                | 137.9x   |
| tsv-wasm   | 66.28      | 917  | 15.09    | 15.17    | 15.30    | 15.39    | 15.66    | 14.90    | 19.51    | 66.5x                 | 66.7x    |
| oxfmt      | 31.58      | 470  | 31.70    | 32.08    | 32.42    | 32.84    | 33.32    | 30.19    | 33.87    | 31.7x                 | 31.7x    |
| biome-wasm | 6.35       | 84   | 157.22   | 158.91   | 163.85   | 165.39   | 167.40   | 154.59   | 167.62   | 6.37x                 | 6.40x    |
| malva-wasm | 12.38      | 174  | 80.81    | 81.12    | 81.50    | 81.70    | 82.42    | 80.16    | 83.37    | 12.4x                 | 12.5x    |

**Files (intersection):** 188

**Throughput:** prettier 0.7 MB/s, tsv 100.0 MB/s, tsv-wasm 48.5 MB/s, oxfmt 23.1 MB/s, biome-wasm 4.6 MB/s, malva-wasm 9.1 MB/s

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
| tsv (ffi) | 5.4 MB | — | 2.7 MB | — | — |
| oxc-parser+oxfmt (napi) | 20.2 MB | 7.6 MB | 7.5 MB | 3.7x | 2.8x |
| tsv format (ffi) | 4.0 MB | — | 1.9 MB | 0.7x | 0.7x |
| tsv parse (ffi) | 2.1 MB | — | 932.5 KB | 0.4x | 0.4x |
| tsv (napi) | 5.7 MB | 191.9 KB | 2.8 MB | 1.1x | 1.0x |
| oxc-parser (napi) | 2.8 MB | 25.7 KB | 1.2 MB | 0.5x | 0.5x |
| oxfmt (napi) | 17.3 MB | 7.5 MB | 6.3 MB | 3.2x | 2.4x |
| yuku-parser (napi) | 726.8 KB | 34.5 KB | 296.7 KB | 0.1x | 0.1x |
| rsvelte-fmt (binary) | 9.5 MB | — | 3.8 MB | 1.8x | 1.4x |
| rsvelte compiler (napi) | 18.3 MB | 36.1 KB | 7.6 MB | 3.4x | 2.9x |
| swc (napi) | 10.8 MB | 18.5 KB | 10.4 MB | 2.0x | 3.9x |
| svelte + acorn-typescript parsers (js bundle) | 500.5 KB | — | 124.9 KB | 0.1x | 0.1x |
| prettier + svelte plugin (js bundle) | 2.2 MB | — | 567.4 KB | 0.6x | 0.4x |
| prettier + parsers (js bundle) | 2.2 MB | — | 567.5 KB | 0.6x | 0.4x |

_`vs tsv` divides native rows by `tsv (ffi)` — the binding this runtime benchmarks (FFI under Deno, N-API under Node/Bun), so the same artifact reads a different ratio in the deno and node/bun reports — and wasm and js-bundle rows by `tsv-wasm`, the portable artifact a JS bundle stands beside. `tsv (ffi)` is a C library no JS loads, so against it a native row’s loader JS is counted on one side only. Of tsv's native rows, `tsv (ffi)` and `tsv (napi)` are the profile-guided build the native rows time; `tsv format (ffi)` and `tsv parse (ffi)` are plain builds, sized only. Each size is the whole set a consumer loads: the binary plus a minified bundle of the JS entry beside it (`of which JS`; entries in `benches/js/size_bundles/js_*.ts`), and `vs tsv` compares those totals. Gzipped ≈ the artifact’s wire size (`gzip -c`, system default level; the `tsv (napi)` platform package also ships the `tsv` CLI binary, so its tarball is larger than this row). `vs tsv (gz)` compares gzipped bytes; `vs tsv` compares raw on-disk bytes. The `js bundle` rows are SYNTHESIZED, not shipped: the canonical tools publish no single artifact, so each is a minified, tree-shaken bundle of the minimum one capability needs (`benches/js/size_bundles/`), built by `deno bundle` during this run._

## Comparisons to tsv (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **121.5x** prettier, **123.0x** oxfmt |
| format typescript (5699f) | **44.6x** prettier, **2.40x** oxfmt |
| format css (188f) | **137.3x** prettier, **4.33x** oxfmt |
| parse svelte (2331f) | **11.5x** svelte/compiler, **17.2x** rsvelte-parse |
| parse typescript (5698f) | **6.12x** acorn-typescript, **6.97x** oxc-parser, **1.68x** oxc-parser-raw, **2.47x** yuku-parser, **8.41x** swc |
| parse css (192f) | **2.67x** svelte/compiler, **2.97x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **50.4x** prettier, **7.99x** biome-wasm |
| format typescript (5699f) | **19.7x** prettier, **5.03x** biome-wasm, **1.74x** dprint-wasm |
| format css (188f) | **66.5x** prettier, **10.4x** biome-wasm, **5.35x** malva-wasm |
| parse svelte (2331f) | **6.24x** svelte/compiler |
| parse typescript (5698f) | **3.45x** acorn-typescript, **4.28x** oxc-parser-wasm, **1.17x** yuku-parser-wasm |
| parse css (192f) | **1.48x** svelte/compiler, **1.64x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. oxc-parser-raw is the same native parse as oxc-parser and hands JS the identical tree (byte parity graded per file), but crosses the boundary as a shared buffer that a generated JS deserializer builds the objects from instead of a JSON string — oxc’s undocumented `experimentalRawTransfer`. Deserialization is eager and complete before `parseSync` returns, so the row materializes the full tree like tsv’s default rows, by the same kind of transfer: tsv’s rows also cross as a binary buffer (the tape) written straight from the AST and built into objects by a generated decoder, as oxc’s does. Native only, and absent under Bun, where oxc does not support raw transfer. yuku-parser (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to within 3 bytes of oxc-parser, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.38x, wasm 1.23x | typescript: native 1.38x, wasm 1.22x | css: native 1.33x, wasm 1.17x

## Unstable Rows

1 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| parse/typescript/yuku-parser-wasm | 4.4% | 5.1% | -5.4% | 3.6% | 22/27 |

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
