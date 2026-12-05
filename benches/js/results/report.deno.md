# tsv benchmark results

**Runtime:** deno

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · deno 2.9.8

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-12-05T16:44:48.610Z — tsv 0.9.0 (f08be8a8)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@e6e8f9111](https://github.com/fuzdev/corpora/tree/e6e8f911158039b162644eaee44f79b14e287749) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (FFI, under Deno) measure the FFI library's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The FFI library's profile is its own: the library itself, in process under Deno through the bench’s own FFI wrapper — every export on every file: the JSON parse, the tape route (the tape export and its decode), parse_internal and format. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.9.10, prettier-plugin-svelte@4.1.1, oxc-parser@0.161.0, @oxc-parser/binding-wasm32-wasi@0.142.0, oxfmt@0.81.0, yuku@0.30.0, @biomejs/wasm-bundler@2.6.10, @dprint/typescript@0.103.4, dprint-plugin-malva@0.16.1, dprint-plugin-markup@0.28.0, postcss@8.5.34, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.22

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.6% apart at the median, 1.8% at the 95th percentile and 4.9% at most (141 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.44       | 24  | 695.72   | 699.66   | 705.03   | 706.98   | 708.19   | 684.53   | 708.51   | baseline                     | baseline |
| tsv                         | 16.58      | 240 | 60.31    | 60.62    | 61.05    | 61.25    | 70.03    | 59.34    | 78.84    | 11.5x                        | 11.5x    |
| tsv-wasm                    | 9.00       | 136 | 110.97   | 111.87   | 112.40   | 112.87   | 113.40   | 109.67   | 113.82   | 6.26x                        | 6.27x    |
| tsv+locations               | 12.00      | 181 | 83.28    | 83.71    | 84.14    | 84.51    | 85.02    | 82.16    | 86.13    | 8.35x                        | 8.35x    |
| tsv-wasm+locations          | 7.37       | 112 | 135.45   | 136.39   | 137.10   | 137.48   | 137.84   | 134.22   | 137.98   | 5.13x                        | 5.14x    |
| tsv-internal                | 43.55      | 572 | 22.94    | 23.10    | 23.33    | 23.49    | 23.91    | 22.78    | 24.08    | 30.3x                        | 30.3x    |
| tsv-wasm-internal           | 20.16      | 257 | 49.56    | 49.97    | 50.23    | 50.52    | 50.73    | 49.09    | 51.07    | 14.0x                        | 14.0x    |
| rsvelte-parse               | 0.97       | 24  | 1035.56  | 1037.12  | 1039.07  | 1039.94  | 1042.98  | 1026.78  | 1043.85  | 0.67x                        | 0.67x    |
| rsvelte-parse-skip-expr-loc | 1.64       | 24  | 610.68   | 614.27   | 615.42   | 616.55   | 616.85   | 605.56   | 616.89   | 1.14x                        | 1.14x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 6.3 MB/s, tsv 72.7 MB/s, tsv-wasm 39.4 MB/s, tsv+locations 52.6 MB/s, tsv-wasm+locations 32.3 MB/s, tsv-internal 190.8 MB/s, tsv-wasm-internal 88.3 MB/s, rsvelte-parse 4.2 MB/s, rsvelte-parse-skip-expr-loc 7.2 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.6x tsv-internal, tsv-wasm 2.2x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.09       | 24  | 10.52   | 10.59   | 10.68   | 10.72   | 10.73   | 10.39   | 10.73   | baseline              | baseline |
| tsv        | 11.60      | 172 | 0.09    | 0.09    | 0.09    | 0.09    | 0.09    | 0.09    | 0.09    | 122.1x                | 122.0x   |
| tsv-wasm   | 4.72       | 72  | 0.21    | 0.21    | 0.21    | 0.21    | 0.21    | 0.21    | 0.21    | 49.7x                 | 49.6x    |
| oxfmt      | 0.09       | 24  | 10.59   | 10.63   | 10.65   | 10.65   | 10.66   | 10.51   | 10.66   | 0.99x                 | 0.99x    |
| biome-wasm | 0.60       | 23  | 1.67    | 1.68    | 1.68    | 1.69    | 1.70    | 1.65    | 1.70    | 6.31x                 | 6.30x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.4 MB/s, tsv 50.7 MB/s, tsv-wasm 20.7 MB/s, oxfmt 0.4 MB/s, biome-wasm 2.6 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2313/2331 (99%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.59       | 24  | 1699.62  | 1705.26  | 1711.19  | 1713.25  | 1723.27  | 1672.42  | 1726.19  | baseline                      | baseline |
| tsv                | 3.58       | 54  | 279.26   | 280.42   | 280.94   | 281.54   | 282.06   | 277.09   | 282.32   | 6.07x                         | 6.09x    |
| tsv-wasm           | 2.00       | 29  | 498.56   | 500.49   | 501.38   | 502.14   | 504.21   | 495.27   | 504.81   | 3.40x                         | 3.41x    |
| tsv+locations      | 2.61       | 41  | 384.01   | 385.76   | 388.23   | 388.78   | 389.15   | 376.81   | 389.26   | 4.42x                         | 4.43x    |
| tsv-wasm+locations | 1.66       | 25  | 603.11   | 605.00   | 605.66   | 605.97   | 606.32   | 600.92   | 606.43   | 2.81x                         | 2.82x    |
| tsv-internal       | 8.48       | 127 | 117.81   | 118.28   | 118.69   | 118.93   | 119.10   | 117.04   | 120.08   | 14.4x                         | 14.4x    |
| tsv-wasm-internal  | 3.96       | 59  | 252.15   | 253.44   | 254.30   | 254.48   | 255.74   | 250.76   | 257.28   | 6.72x                         | 6.74x    |
| oxc-parser         | 0.52       | 24  | 1934.44  | 1939.98  | 1945.56  | 1946.55  | 1952.05  | 1925.55  | 1953.67  | 0.88x                         | 0.88x    |
| oxc-parser-wasm    | 0.47       | 24  | 2120.28  | 2129.17  | 2141.45  | 2143.00  | 2143.90  | 2100.95  | 2144.13  | 0.80x                         | 0.80x    |
| oxc-parser-raw     | 2.12       | 33  | 473.67   | 486.11   | 489.42   | 491.83   | 492.86   | 451.53   | 492.89   | 3.59x                         | 3.59x    |
| yuku               | 3.96       | 57  | 252.38   | 253.43   | 255.87   | 256.48   | 260.14   | 248.96   | 261.33   | 6.73x                         | 6.73x    |
| yuku-wasm          | 1.87       | 30  | 533.26   | 540.07   | 543.19   | 543.83   | 545.45   | 528.83   | 546.01   | 3.17x                         | 3.19x    |
| swc                | 0.43       | 24  | 2341.62  | 2348.52  | 2351.57  | 2353.89  | 2358.65  | 2324.58  | 2359.98  | 0.72x                         | 0.73x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 15.9 MB/s, tsv 96.6 MB/s, tsv-wasm 54.1 MB/s, tsv+locations 70.4 MB/s, tsv-wasm+locations 44.7 MB/s, tsv-internal 228.9 MB/s, tsv-wasm-internal 106.9 MB/s, oxc-parser 13.9 MB/s, oxc-parser-wasm 12.7 MB/s, oxc-parser-raw 57.1 MB/s, yuku 106.9 MB/s, yuku-wasm 50.4 MB/s, swc 11.5 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-internal 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), oxc-parser-raw 5700/5700 (100%), yuku 5700/5700 (100%), yuku-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.4x tsv-internal, tsv-wasm 2.0x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.05       | 24 | 21.35   | 21.41   | 21.50   | 21.52   | 21.57   | 21.11   | 21.58   | baseline              | baseline |
| tsv         | 2.13       | 33 | 0.47    | 0.47    | 0.47    | 0.47    | 0.47    | 0.47    | 0.47    | 45.4x                 | 45.5x    |
| tsv-wasm    | 0.95       | 24 | 1.06    | 1.06    | 1.06    | 1.06    | 1.06    | 1.05    | 1.06    | 20.2x                 | 20.2x    |
| oxfmt       | 0.89       | 24 | 1.11    | 1.13    | 1.14    | 1.14    | 1.15    | 1.08    | 1.15    | 19.1x                 | 19.1x    |
| biome-wasm  | 0.19       | 24 | 5.31    | 5.36    | 5.37    | 5.38    | 5.38    | 5.27    | 5.38    | 4.01x                 | 4.02x    |
| dprint-wasm | 0.54       | 24 | 1.84    | 1.85    | 1.86    | 1.86    | 1.86    | 1.83    | 1.86    | 11.6x                 | 11.6x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.3 MB/s, tsv 57.5 MB/s, tsv-wasm 25.5 MB/s, oxfmt 24.2 MB/s, biome-wasm 5.1 MB/s, dprint-wasm 14.7 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 51.34      | 770  | 19.38    | 19.78    | 20.11    | 20.29    | 20.53    | 18.75    | 21.21    | baseline                     | baseline |
| tsv                | 134.85     | 1793 | 7.42     | 7.51     | 7.65     | 7.80     | 8.04     | 7.25     | 11.46    | 2.63x                        | 2.61x    |
| tsv-wasm           | 75.78      | 1026 | 13.18    | 13.31    | 13.48    | 13.60    | 13.75    | 12.96    | 14.24    | 1.48x                        | 1.47x    |
| tsv+locations      | 103.30     | 1342 | 9.68     | 9.84     | 10.50    | 10.72    | 10.95    | 9.43     | 11.63    | 2.01x                        | 2.00x    |
| tsv-wasm+locations | 64.40      | 964  | 15.50    | 15.64    | 15.77    | 15.87    | 16.07    | 15.17    | 16.35    | 1.25x                        | 1.25x    |
| tsv-internal       | 258.50     | 3375 | 3.87     | 3.88     | 3.92     | 3.95     | 4.04     | 3.84     | 4.97     | 5.03x                        | 5.01x    |
| tsv-wasm-internal  | 124.30     | 1674 | 8.04     | 8.09     | 8.12     | 8.16     | 8.31     | 7.97     | 12.04    | 2.42x                        | 2.41x    |
| postcss            | 45.26      | 628  | 21.98    | 22.47    | 22.69    | 22.84    | 23.08    | 21.47    | 23.36    | 0.88x                        | 0.88x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 39.9 MB/s, tsv 104.9 MB/s, tsv-wasm 59.0 MB/s, tsv+locations 80.4 MB/s, tsv-wasm+locations 50.1 MB/s, tsv-internal 201.1 MB/s, tsv-wasm-internal 96.7 MB/s, postcss 35.2 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 1.9x tsv-internal, tsv-wasm 1.6x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 1.00       | 24   | 1001.27  | 1024.26  | 1038.73  | 1040.24  | 1048.89  | 962.11   | 1051.46  | baseline              | baseline |
| tsv        | 135.88     | 1865 | 7.35     | 7.41     | 7.48     | 7.54     | 7.72     | 7.27     | 8.09     | 136.1x                | 136.2x   |
| tsv-wasm   | 66.45      | 927  | 15.05    | 15.12    | 15.18    | 15.26    | 15.53    | 14.89    | 19.36    | 66.5x                 | 66.5x    |
| oxfmt      | 31.32      | 467  | 31.92    | 32.33    | 32.72    | 33.09    | 34.05    | 30.26    | 35.03    | 31.4x                 | 31.4x    |
| biome-wasm | 6.37       | 87   | 156.28   | 158.33   | 162.41   | 164.79   | 166.23   | 153.00   | 166.62   | 6.38x                 | 6.41x    |
| malva-wasm | 12.36      | 170  | 80.89    | 81.27    | 81.69    | 81.96    | 82.63    | 80.20    | 83.10    | 12.4x                 | 12.4x    |

**Files (intersection):** 188

**Throughput:** prettier 0.7 MB/s, tsv 99.4 MB/s, tsv-wasm 48.6 MB/s, oxfmt 22.9 MB/s, biome-wasm 4.7 MB/s, malva-wasm 9.0 MB/s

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
| tsv (ffi) | 5.4 MB | — | 2.7 MB | — | — |
| oxc-parser+oxfmt (napi) | 20.2 MB | 7.6 MB | 7.5 MB | 3.7x | 2.8x |
| tsv format (ffi) | 4.0 MB | — | 1.9 MB | 0.7x | 0.7x |
| tsv parse (ffi) | 2.1 MB | — | 932.5 KB | 0.4x | 0.4x |
| tsv (napi) | 5.7 MB | 192.8 KB | 2.8 MB | 1.1x | 1.0x |
| oxc-parser (napi) | 2.8 MB | 25.7 KB | 1.2 MB | 0.5x | 0.5x |
| oxfmt (napi) | 17.3 MB | 7.5 MB | 6.3 MB | 3.2x | 2.4x |
| yuku (napi) | 2.0 MB | 208.6 KB | 689.7 KB | 0.4x | 0.3x |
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
| format svelte (2329f) | **122.1x** prettier, **122.8x** oxfmt |
| format typescript (5699f) | **45.4x** prettier, **2.38x** oxfmt |
| format css (188f) | **136.1x** prettier, **4.34x** oxfmt |
| parse svelte (2331f) | **11.5x** svelte/compiler, **17.2x** rsvelte-parse |
| parse typescript (5698f) | **6.07x** acorn-typescript, **6.93x** oxc-parser, **1.69x** oxc-parser-raw, **0.90x** yuku, **8.38x** swc |
| parse css (192f) | **2.63x** svelte/compiler, **2.98x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **49.7x** prettier, **7.88x** biome-wasm |
| format typescript (5699f) | **20.2x** prettier, **5.03x** biome-wasm, **1.74x** dprint-wasm |
| format css (188f) | **66.5x** prettier, **10.4x** biome-wasm, **5.38x** malva-wasm |
| parse svelte (2331f) | **6.26x** svelte/compiler |
| parse typescript (5698f) | **3.40x** acorn-typescript, **4.25x** oxc-parser-wasm, **1.07x** yuku-wasm |
| parse css (192f) | **1.48x** svelte/compiler, **1.67x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. oxc-parser-raw is the same native parse as oxc-parser and hands JS the identical tree (byte parity graded per file), but crosses the boundary as a shared buffer that a generated JS deserializer builds the objects from instead of a JSON string — oxc’s undocumented `experimentalRawTransfer`. Deserialization is eager and complete before `parseSync` returns, so the row materializes the full tree like tsv’s default rows, by the same kind of transfer: tsv’s rows also cross as a binary buffer (the tape) written straight from the AST and built into objects by a generated decoder, as oxc’s does. Native only, and absent under Bun, where oxc does not support raw transfer. yuku (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to exactly oxc-parser’s length, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.38x, wasm 1.22x | typescript: native 1.37x, wasm 1.21x | css: native 1.31x, wasm 1.18x

## Unstable Rows

1 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| format/css/prettier | 2.8% | 2.8% | -5.1% | 4.9% | 24/24 |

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
