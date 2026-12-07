# tsv benchmark results

**Runtime:** deno

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · deno 2.9.8

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-12-06T21:11:18.752Z — tsv 0.10.0 (98ab4dd7)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@e6e8f9111](https://github.com/fuzdev/corpora/tree/e6e8f911158039b162644eaee44f79b14e287749) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (FFI, under Deno) measure the FFI library's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The FFI library's profile is its own: the library itself, in process under Deno through the bench’s own FFI wrapper — every export on every file: the JSON parse, the tape route (the tape export and its decode), parse_internal and format. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.10.2, prettier-plugin-svelte@4.2.0, oxc-parser@0.161.0, oxfmt@0.81.0, yuku@0.30.0, @biomejs/wasm-bundler@2.6.10, @dprint/typescript@0.104.0, dprint-plugin-malva@0.16.1, dprint-plugin-markup@0.28.0, postcss@8.5.34, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.30

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.5% apart at the median, 1.8% at the 95th percentile and 5.2% at most (141 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.44       | 24  | 696.32   | 699.58   | 704.52   | 706.32   | 708.01   | 687.51   | 708.43   | baseline                     | baseline |
| tsv                         | 16.71      | 241 | 59.81    | 60.19    | 60.59    | 60.87    | 69.55    | 59.01    | 73.41    | 11.6x                        | 11.6x    |
| tsv-wasm                    | 9.05       | 134 | 110.55   | 110.91   | 111.51   | 111.83   | 112.33   | 109.39   | 114.21   | 6.30x                        | 6.30x    |
| tsv+locations               | 12.02      | 179 | 83.21    | 83.54    | 84.08    | 84.53    | 85.03    | 81.99    | 86.03    | 8.37x                        | 8.37x    |
| tsv-wasm+locations          | 7.40       | 107 | 135.03   | 135.40   | 136.06   | 136.35   | 136.71   | 133.51   | 136.93   | 5.16x                        | 5.16x    |
| tsv-internal                | 43.47      | 614 | 22.98    | 23.12    | 23.36    | 23.50    | 23.95    | 22.71    | 24.52    | 30.3x                        | 30.3x    |
| tsv-wasm-internal           | 20.23      | 265 | 49.49    | 49.62    | 49.99    | 50.14    | 50.43    | 48.99    | 50.53    | 14.1x                        | 14.1x    |
| rsvelte-parse               | 0.96       | 22  | 1038.21  | 1043.20  | 1045.13  | 1045.99  | 1046.49  | 1033.96  | 1046.61  | 0.67x                        | 0.67x    |
| rsvelte-parse-skip-expr-loc | 1.64       | 27  | 610.29   | 610.91   | 611.42   | 611.89   | 612.28   | 607.59   | 612.36   | 1.14x                        | 1.14x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 6.3 MB/s, tsv 73.2 MB/s, tsv-wasm 39.6 MB/s, tsv+locations 52.7 MB/s, tsv-wasm+locations 32.4 MB/s, tsv-internal 190.5 MB/s, tsv-wasm-internal 88.6 MB/s, rsvelte-parse 4.2 MB/s, rsvelte-parse-skip-expr-loc 7.2 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.6x tsv-internal, tsv-wasm 2.2x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.09       | 23  | 10.75   | 10.77   | 10.79   | 10.80   | 10.82   | 10.65   | 10.83   | baseline              | baseline |
| tsv        | 11.47      | 172 | 0.09    | 0.09    | 0.09    | 0.09    | 0.09    | 0.09    | 0.09    | 123.3x                | 123.3x   |
| tsv-wasm   | 4.72       | 71  | 0.21    | 0.21    | 0.21    | 0.21    | 0.22    | 0.21    | 0.22    | 50.7x                 | 50.7x    |
| oxfmt      | 0.09       | 23  | 10.61   | 10.66   | 10.68   | 10.73   | 10.75   | 10.52   | 10.75   | 1.01x                 | 1.01x    |
| biome-wasm | 0.60       | 24  | 1.67    | 1.67    | 1.68    | 1.68    | 1.69    | 1.64    | 1.69    | 6.46x                 | 6.45x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.4 MB/s, tsv 50.2 MB/s, tsv-wasm 20.6 MB/s, oxfmt 0.4 MB/s, biome-wasm 2.6 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2313/2331 (99%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.58       | 24  | 1708.21  | 1722.36  | 1730.74  | 1733.58  | 1739.78  | 1690.33  | 1741.53  | baseline                      | baseline |
| tsv                | 3.57       | 54  | 280.17   | 280.73   | 281.88   | 282.29   | 282.63   | 277.55   | 282.80   | 6.10x                         | 6.10x    |
| tsv-wasm           | 2.00       | 30  | 501.09   | 503.48   | 504.36   | 504.58   | 507.35   | 496.95   | 508.50   | 3.41x                         | 3.41x    |
| tsv+locations      | 2.60       | 39  | 384.81   | 386.27   | 386.63   | 386.99   | 389.29   | 379.58   | 389.94   | 4.45x                         | 4.44x    |
| tsv-wasm+locations | 1.66       | 27  | 601.39   | 606.98   | 610.13   | 610.36   | 611.27   | 595.27   | 611.58   | 2.84x                         | 2.84x    |
| tsv-internal       | 8.41       | 127 | 118.84   | 119.37   | 119.72   | 119.87   | 120.10   | 117.58   | 120.15   | 14.4x                         | 14.4x    |
| tsv-wasm-internal  | 3.93       | 59  | 254.23   | 255.09   | 256.00   | 256.34   | 257.95   | 252.04   | 260.16   | 6.73x                         | 6.72x    |
| oxc-parser         | 0.52       | 21  | 1935.07  | 1939.39  | 1950.31  | 1955.13  | 1956.45  | 1917.73  | 1956.79  | 0.88x                         | 0.88x    |
| oxc-parser-wasm    | 0.48       | 22  | 2082.45  | 2087.72  | 2100.40  | 2104.47  | 2111.57  | 2074.39  | 2113.64  | 0.82x                         | 0.82x    |
| oxc-parser-raw     | 2.11       | 33  | 477.93   | 487.25   | 491.83   | 492.34   | 493.01   | 454.03   | 493.31   | 3.61x                         | 3.57x    |
| yuku               | 3.96       | 58  | 252.33   | 254.44   | 257.12   | 257.77   | 259.27   | 248.58   | 259.47   | 6.77x                         | 6.77x    |
| yuku-wasm          | 1.87       | 26  | 534.77   | 536.65   | 538.44   | 539.41   | 540.68   | 529.16   | 540.91   | 3.20x                         | 3.19x    |
| swc                | 0.41       | 24  | 2454.16  | 2460.77  | 2464.13  | 2466.65  | 2471.59  | 2435.51  | 2472.95  | 0.70x                         | 0.70x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 15.8 MB/s, tsv 96.3 MB/s, tsv-wasm 53.8 MB/s, tsv+locations 70.1 MB/s, tsv-wasm+locations 44.8 MB/s, tsv-internal 226.9 MB/s, tsv-wasm-internal 106.1 MB/s, oxc-parser 13.9 MB/s, oxc-parser-wasm 13.0 MB/s, oxc-parser-raw 57.0 MB/s, yuku 106.7 MB/s, yuku-wasm 50.5 MB/s, swc 11.0 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-internal 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), oxc-parser-raw 5700/5700 (100%), yuku 5700/5700 (100%), yuku-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.4x tsv-internal, tsv-wasm 2.0x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.05       | 23 | 19.71   | 20.67   | 20.76   | 20.77   | 20.78   | 19.55   | 20.78   | baseline              | baseline |
| tsv         | 2.08       | 31 | 0.48    | 0.48    | 0.48    | 0.48    | 0.48    | 0.48    | 0.48    | 41.7x                 | 41.1x    |
| tsv-wasm    | 0.93       | 24 | 1.07    | 1.08    | 1.08    | 1.08    | 1.08    | 1.06    | 1.08    | 18.7x                 | 18.4x    |
| oxfmt       | 0.90       | 24 | 1.12    | 1.12    | 1.12    | 1.12    | 1.13    | 1.08    | 1.13    | 18.0x                 | 17.6x    |
| biome-wasm  | 0.19       | 23 | 5.33    | 5.34    | 5.36    | 5.36    | 5.38    | 5.31    | 5.39    | 3.75x                 | 3.70x    |
| dprint-wasm | 0.54       | 21 | 1.84    | 1.86    | 1.86    | 1.86    | 1.87    | 1.83    | 1.87    | 10.9x                 | 10.7x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.3 MB/s, tsv 56.3 MB/s, tsv-wasm 25.2 MB/s, oxfmt 24.2 MB/s, biome-wasm 5.1 MB/s, dprint-wasm 14.6 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 51.26      | 759  | 19.42    | 19.82    | 20.10    | 20.31    | 20.86    | 18.74    | 21.78    | baseline                     | baseline |
| tsv                | 136.35     | 1826 | 7.31     | 7.42     | 7.53     | 7.71     | 7.89     | 7.22     | 9.81     | 2.66x                        | 2.66x    |
| tsv-wasm           | 74.82      | 1008 | 13.30    | 13.64    | 13.79    | 13.89    | 14.28    | 13.04    | 17.20    | 1.46x                        | 1.46x    |
| tsv+locations      | 103.55     | 1345 | 9.65     | 9.81     | 10.54    | 10.69    | 10.96    | 9.40     | 12.64    | 2.02x                        | 2.01x    |
| tsv-wasm+locations | 64.71      | 949  | 15.44    | 15.56    | 15.69    | 15.81    | 16.20    | 15.19    | 17.23    | 1.26x                        | 1.26x    |
| tsv-internal       | 259.82     | 3556 | 3.85     | 3.86     | 3.90     | 3.92     | 4.01     | 3.81     | 6.17     | 5.07x                        | 5.05x    |
| tsv-wasm-internal  | 125.38     | 1746 | 7.99     | 8.01     | 8.05     | 8.10     | 8.25     | 7.87     | 12.39    | 2.45x                        | 2.43x    |
| postcss            | 45.89      | 629  | 21.80    | 21.94    | 22.20    | 22.26    | 22.65    | 21.38    | 23.49    | 0.90x                        | 0.89x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 39.9 MB/s, tsv 106.1 MB/s, tsv-wasm 58.2 MB/s, tsv+locations 80.6 MB/s, tsv-wasm+locations 50.3 MB/s, tsv-internal 202.1 MB/s, tsv-wasm-internal 97.5 MB/s, postcss 35.7 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 1.9x tsv-internal, tsv-wasm 1.7x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 1.02       | 22   | 983.29   | 994.03   | 1007.46  | 1018.59  | 1041.82  | 968.91   | 1048.42  | baseline              | baseline |
| tsv        | 133.78     | 1801 | 7.47     | 7.53     | 7.61     | 7.66     | 7.82     | 7.38     | 8.04     | 131.6x                | 131.6x   |
| tsv-wasm   | 64.96      | 916  | 15.38    | 15.52    | 15.62    | 15.68    | 15.88    | 15.20    | 16.13    | 63.9x                 | 63.9x    |
| oxfmt      | 31.68      | 473  | 31.61    | 32.00    | 32.48    | 32.73    | 33.50    | 29.95    | 34.22    | 31.2x                 | 31.1x    |
| biome-wasm | 6.38       | 86   | 156.41   | 158.12   | 161.87   | 164.85   | 166.18   | 153.73   | 166.51   | 6.28x                 | 6.29x    |
| malva-wasm | 12.39      | 168  | 80.68    | 80.88    | 81.40    | 81.60    | 81.82    | 80.20    | 82.02    | 12.2x                 | 12.2x    |

**Files (intersection):** 188

**Throughput:** prettier 0.7 MB/s, tsv 97.8 MB/s, tsv-wasm 47.5 MB/s, oxfmt 23.2 MB/s, biome-wasm 4.7 MB/s, malva-wasm 9.1 MB/s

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
| tsv (ffi) | 5.4 MB | — | 2.7 MB | — | — |
| oxc-parser+oxfmt (napi) | 20.2 MB | 7.6 MB | 7.5 MB | 3.7x | 2.8x |
| tsv format (ffi) | 4.0 MB | — | 1.9 MB | 0.7x | 0.7x |
| tsv parse (ffi) | 2.1 MB | — | 933.1 KB | 0.4x | 0.4x |
| tsv (napi) | 5.7 MB | 192.9 KB | 2.8 MB | 1.1x | 1.0x |
| oxc-parser (napi) | 2.8 MB | 25.7 KB | 1.2 MB | 0.5x | 0.5x |
| oxfmt (napi) | 17.3 MB | 7.5 MB | 6.3 MB | 3.2x | 2.4x |
| yuku (napi) | 2.0 MB | 208.6 KB | 689.7 KB | 0.4x | 0.3x |
| rsvelte-fmt (binary) | 9.5 MB | — | 3.8 MB | 1.8x | 1.4x |
| rsvelte compiler (napi) | 18.3 MB | 36.1 KB | 7.6 MB | 3.4x | 2.9x |
| swc (napi) | 9.7 MB | 16.9 KB | 9.3 MB | 1.8x | 3.5x |
| svelte + acorn-typescript parsers (js bundle) | 500.5 KB | — | 124.9 KB | 0.1x | 0.1x |
| prettier + svelte plugin (js bundle) | 2.2 MB | — | 571.5 KB | 0.6x | 0.4x |
| prettier + parsers (js bundle) | 2.2 MB | — | 571.8 KB | 0.6x | 0.4x |

_`vs tsv` divides native rows by `tsv (ffi)` — the binding this runtime benchmarks (FFI under Deno, N-API under Node/Bun), so the same artifact reads a different ratio in the deno and node/bun reports — and wasm and js-bundle rows by `tsv-wasm`, the portable artifact a JS bundle stands beside. `tsv (ffi)` is a C library no JS loads, so against it a native row’s loader JS is counted on one side only. Of tsv's native rows, `tsv (ffi)` and `tsv (napi)` are the profile-guided build the native rows time; `tsv format (ffi)` and `tsv parse (ffi)` are plain builds, sized only. Each size is the whole set a consumer loads: the binary plus a minified bundle of the JS entry beside it (`of which JS`; entries in `benches/js/size_bundles/js_*.ts`), and `vs tsv` compares those totals. Gzipped ≈ the artifact’s wire size (`gzip -c`, system default level; the `tsv (napi)` platform package also ships the `tsv` CLI binary, so its tarball is larger than this row). `vs tsv (gz)` compares gzipped bytes; `vs tsv` compares raw on-disk bytes. The `js bundle` rows are SYNTHESIZED, not shipped: the canonical tools publish no single artifact, so each is a minified, tree-shaken bundle of the minimum one capability needs (`benches/js/size_bundles/`), built by `deno bundle` during this run._

## Comparisons to tsv (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **123.3x** prettier, **121.7x** oxfmt |
| format typescript (5699f) | **41.7x** prettier, **2.32x** oxfmt |
| format css (188f) | **131.6x** prettier, **4.22x** oxfmt |
| parse svelte (2331f) | **11.6x** svelte/compiler, **17.4x** rsvelte-parse |
| parse typescript (5698f) | **6.10x** acorn-typescript, **6.91x** oxc-parser, **1.69x** oxc-parser-raw, **0.90x** yuku, **8.76x** swc |
| parse css (192f) | **2.66x** svelte/compiler, **2.97x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **50.7x** prettier, **7.85x** biome-wasm |
| format typescript (5699f) | **18.7x** prettier, **4.98x** biome-wasm, **1.72x** dprint-wasm |
| format css (188f) | **63.9x** prettier, **10.2x** biome-wasm, **5.24x** malva-wasm |
| parse svelte (2331f) | **6.30x** svelte/compiler |
| parse typescript (5698f) | **3.41x** acorn-typescript, **4.15x** oxc-parser-wasm, **1.07x** yuku-wasm |
| parse css (192f) | **1.46x** svelte/compiler, **1.63x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. oxc-parser-raw is the same native parse as oxc-parser and hands JS the identical tree (byte parity graded per file), but crosses the boundary as a shared buffer that a generated JS deserializer builds the objects from instead of a JSON string — oxc’s undocumented `experimentalRawTransfer`. Deserialization is eager and complete before `parseSync` returns, so the row materializes the full tree like tsv’s default rows, by the same kind of transfer: tsv’s rows also cross as a binary buffer (the tape) written straight from the AST and built into objects by a generated decoder, as oxc’s does. Native only, and absent under Bun, where oxc does not support raw transfer. yuku (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to exactly oxc-parser’s length, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.39x, wasm 1.22x | typescript: native 1.37x, wasm 1.20x | css: native 1.32x, wasm 1.16x

## Unstable Rows

2 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| parse/typescript/oxc-parser-raw | 3.3% | 3.3% | +6.2% | 0.8% | 33/33 |
| format/typescript/prettier | 2.5% | 2.5% | -0.4% | 5.2% | 23/24 |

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
