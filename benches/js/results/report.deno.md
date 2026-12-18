# tsv benchmark results

**Runtime:** deno

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · deno 2.9.9

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-12-17T23:13:53.676Z — tsv 0.13.0 (b67d8d4e)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@f4f0cf7cb](https://github.com/fuzdev/corpora/tree/f4f0cf7cbcfff5d534d032ca9c9e05697a28b7b3) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (FFI, under Deno) measure the FFI library's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The FFI library's profile is its own: the library itself, in process under Deno through the bench’s own FFI wrapper — every export on every file: the JSON parse, the tape route (the tape export and its decode), parse_internal and format. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.10.2, prettier-plugin-svelte@4.2.0, oxc-parser@0.163.0, oxfmt@0.83.0, yuku@0.30.2, @biomejs/wasm-bundler@2.6.11, @dprint/typescript@0.104.2, dprint-plugin-malva@0.16.2, dprint-plugin-markup@0.28.0, postcss@8.5.35, @rsvelte/fmt@0.7.27, @rsvelte/vite-plugin-svelte-native@0.3.19 (targets svelte@5.57.3), @swc/core@1.16.31

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.5% apart at the median, 2.8% at the 95th percentile and 6.7% at most (141 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.56       | 24  | 646.28   | 648.12   | 650.19   | 650.79   | 652.13   | 627.84   | 652.51   | baseline                     | baseline |
| tsv                         | 17.53      | 255 | 57.07    | 57.49    | 58.01    | 58.37    | 65.82    | 55.93    | 77.00    | 11.2x                        | 11.3x    |
| tsv-wasm                    | 9.92       | 138 | 100.80   | 101.17   | 101.73   | 101.91   | 102.63   | 100.12   | 104.97   | 6.36x                        | 6.41x    |
| tsv+locations               | 12.58      | 184 | 79.42    | 79.84    | 80.32    | 80.75    | 82.71    | 78.37    | 86.34    | 8.07x                        | 8.14x    |
| tsv-wasm+locations          | 7.93       | 121 | 126.03   | 127.07   | 127.57   | 127.86   | 128.43   | 123.82   | 128.60   | 5.09x                        | 5.13x    |
| tsv-internal                | 44.11      | 622 | 22.64    | 22.79    | 22.95    | 23.09    | 23.37    | 22.45    | 23.52    | 28.3x                        | 28.5x    |
| tsv-wasm-internal           | 20.51      | 284 | 48.67    | 49.27    | 49.41    | 49.60    | 50.13    | 48.02    | 50.28    | 13.2x                        | 13.3x    |
| rsvelte-parse               | 0.96       | 24  | 1035.75  | 1039.17  | 1040.40  | 1040.65  | 1042.11  | 1031.06  | 1042.54  | 0.62x                        | 0.62x    |
| rsvelte-parse-skip-expr-loc | 1.66       | 24  | 604.45   | 604.67   | 604.92   | 605.37   | 606.92   | 601.40   | 607.40   | 1.06x                        | 1.07x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 6.8 MB/s, tsv 76.8 MB/s, tsv-wasm 43.4 MB/s, tsv+locations 55.1 MB/s, tsv-wasm+locations 34.8 MB/s, tsv-internal 193.3 MB/s, tsv-wasm-internal 89.8 MB/s, rsvelte-parse 4.2 MB/s, rsvelte-parse-skip-expr-loc 7.3 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.5x tsv-internal, tsv-wasm 2.1x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.09       | 22  | 11.27   | 11.33   | 11.37   | 11.44   | 11.45   | 10.97   | 11.45   | baseline              | baseline |
| tsv        | 12.93      | 176 | 0.08    | 0.08    | 0.08    | 0.08    | 0.08    | 0.08    | 0.08    | 145.2x                | 145.7x   |
| tsv-wasm   | 5.06       | 76  | 0.20    | 0.20    | 0.20    | 0.20    | 0.20    | 0.20    | 0.20    | 56.8x                 | 57.0x    |
| oxfmt      | 0.09       | 24  | 10.97   | 11.01   | 11.06   | 11.09   | 11.09   | 10.84   | 11.10   | 1.02x                 | 1.03x    |
| biome-wasm | 0.60       | 24  | 1.66    | 1.67    | 1.68    | 1.69    | 1.69    | 1.65    | 1.70    | 6.74x                 | 6.77x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.4 MB/s, tsv 56.6 MB/s, tsv-wasm 22.1 MB/s, oxfmt 0.4 MB/s, biome-wasm 2.6 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2313/2331 (99%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.63       | 24  | 1598.17  | 1603.98  | 1606.51  | 1607.20  | 1607.34  | 1584.10  | 1607.34  | baseline                      | baseline |
| tsv                | 3.91       | 59  | 255.71   | 256.11   | 256.61   | 257.40   | 259.58   | 253.69   | 261.84   | 6.25x                         | 6.25x    |
| tsv-wasm           | 2.15       | 33  | 463.29   | 467.08   | 468.44   | 468.75   | 469.66   | 458.73   | 469.98   | 3.44x                         | 3.45x    |
| tsv+locations      | 2.79       | 42  | 357.55   | 358.97   | 360.29   | 360.74   | 361.46   | 354.68   | 361.66   | 4.47x                         | 4.47x    |
| tsv-wasm+locations | 1.82       | 30  | 550.89   | 552.05   | 553.09   | 554.17   | 555.70   | 547.39   | 556.05   | 2.90x                         | 2.90x    |
| tsv-internal       | 8.77       | 130 | 114.02   | 114.43   | 115.03   | 115.29   | 115.95   | 112.95   | 116.19   | 14.0x                         | 14.0x    |
| tsv-wasm-internal  | 4.05       | 62  | 247.04   | 247.46   | 247.82   | 248.07   | 248.35   | 245.07   | 248.57   | 6.47x                         | 6.47x    |
| oxc-parser         | 0.52       | 24  | 1923.87  | 1928.32  | 1931.22  | 1931.34  | 1934.88  | 1903.37  | 1935.93  | 0.83x                         | 0.83x    |
| oxc-parser-wasm    | 0.48       | 23  | 2067.30  | 2077.49  | 2082.90  | 2085.93  | 2096.03  | 2051.06  | 2098.89  | 0.77x                         | 0.77x    |
| oxc-parser-raw     | 3.97       | 60  | 251.97   | 252.80   | 253.61   | 254.30   | 254.80   | 249.62   | 254.87   | 6.34x                         | 6.34x    |
| yuku               | 3.93       | 59  | 254.01   | 255.48   | 256.31   | 257.30   | 258.91   | 250.95   | 259.26   | 6.29x                         | 6.29x    |
| yuku-wasm          | 1.82       | 28  | 550.96   | 551.69   | 553.50   | 553.82   | 554.49   | 549.17   | 554.69   | 2.90x                         | 2.90x    |
| swc                | 0.41       | 24  | 2421.42  | 2555.06  | 2562.83  | 2564.52  | 2567.67  | 2394.12  | 2568.58  | 0.65x                         | 0.66x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 16.9 MB/s, tsv 105.6 MB/s, tsv-wasm 58.1 MB/s, tsv+locations 75.4 MB/s, tsv-wasm+locations 49.0 MB/s, tsv-internal 236.5 MB/s, tsv-wasm-internal 109.3 MB/s, oxc-parser 14.0 MB/s, oxc-parser-wasm 13.0 MB/s, oxc-parser-raw 107.1 MB/s, yuku 106.2 MB/s, yuku-wasm 49.0 MB/s, swc 11.0 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-internal 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), oxc-parser-raw 5700/5700 (100%), yuku 5700/5700 (100%), yuku-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.2x tsv-internal, tsv-wasm 1.9x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.05       | 23 | 21.50   | 21.85   | 22.17   | 22.20   | 22.23   | 21.32   | 22.24   | baseline              | baseline |
| tsv         | 2.38       | 36 | 0.42    | 0.42    | 0.42    | 0.42    | 0.43    | 0.42    | 0.43    | 51.5x                 | 51.2x    |
| tsv-wasm    | 0.99       | 24 | 1.00    | 1.01    | 1.02    | 1.02    | 1.02    | 1.00    | 1.02    | 21.5x                 | 21.4x    |
| oxfmt       | 0.92       | 24 | 1.09    | 1.10    | 1.11    | 1.11    | 1.12    | 1.07    | 1.12    | 19.8x                 | 19.7x    |
| biome-wasm  | 0.19       | 24 | 5.33    | 5.35    | 5.36    | 5.37    | 5.39    | 5.29    | 5.39    | 4.06x                 | 4.03x    |
| dprint-wasm | 0.54       | 22 | 1.85    | 1.85    | 1.85    | 1.86    | 1.86    | 1.83    | 1.86    | 11.7x                 | 11.6x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.2 MB/s, tsv 64.2 MB/s, tsv-wasm 26.8 MB/s, oxfmt 24.7 MB/s, biome-wasm 5.1 MB/s, dprint-wasm 14.6 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 50.27      | 748  | 19.81    | 20.19    | 20.53    | 20.77    | 21.08    | 19.20    | 24.45    | baseline                     | baseline |
| tsv                | 144.04     | 1863 | 6.93     | 7.02     | 7.13     | 7.23     | 7.45     | 6.85     | 10.91    | 2.87x                        | 2.86x    |
| tsv-wasm           | 83.26      | 1062 | 12.01    | 12.14    | 12.37    | 12.49    | 12.66    | 11.79    | 13.59    | 1.66x                        | 1.65x    |
| tsv+locations      | 107.53     | 1397 | 9.29     | 9.45     | 9.98     | 10.16    | 10.42    | 9.05     | 11.20    | 2.14x                        | 2.13x    |
| tsv-wasm+locations | 70.16      | 981  | 14.26    | 14.38    | 14.62    | 15.10    | 15.54    | 13.94    | 16.10    | 1.40x                        | 1.39x    |
| tsv-internal       | 257.38     | 3559 | 3.89     | 3.91     | 3.92     | 3.95     | 4.05     | 3.84     | 5.00     | 5.12x                        | 5.09x    |
| tsv-wasm-internal  | 127.29     | 1737 | 7.87     | 7.90     | 7.93     | 7.96     | 8.08     | 7.76     | 11.88    | 2.53x                        | 2.52x    |
| postcss            | 47.11      | 696  | 21.19    | 21.50    | 21.79    | 21.96    | 22.21    | 20.59    | 23.08    | 0.94x                        | 0.93x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 39.1 MB/s, tsv 112.1 MB/s, tsv-wasm 64.8 MB/s, tsv+locations 83.7 MB/s, tsv-wasm+locations 54.6 MB/s, tsv-internal 200.2 MB/s, tsv-wasm-internal 99.0 MB/s, postcss 36.6 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 1.8x tsv-internal, tsv-wasm 1.5x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 1.00       | 24   | 999.32   | 1011.17  | 1019.99  | 1022.51  | 1031.47  | 969.09   | 1034.02  | baseline              | baseline |
| tsv        | 137.92     | 1897 | 7.25     | 7.30     | 7.36     | 7.42     | 7.58     | 7.15     | 11.60    | 137.7x                | 137.9x   |
| tsv-wasm   | 66.66      | 936  | 15.01    | 15.07    | 15.18    | 15.23    | 15.49    | 14.80    | 16.02    | 66.6x                 | 66.6x    |
| oxfmt      | 38.19      | 574  | 26.22    | 26.71    | 27.13    | 27.35    | 28.06    | 24.77    | 28.66    | 38.1x                 | 38.1x    |
| biome-wasm | 6.35       | 90   | 157.26   | 158.54   | 160.34   | 161.04   | 162.04   | 154.56   | 163.37   | 6.34x                 | 6.35x    |
| malva-wasm | 24.62      | 343  | 40.66    | 40.81    | 41.01    | 41.26    | 41.65    | 40.16    | 42.10    | 24.6x                 | 24.6x    |

**Files (intersection):** 188

**Throughput:** prettier 0.7 MB/s, tsv 100.9 MB/s, tsv-wasm 48.7 MB/s, oxfmt 27.9 MB/s, biome-wasm 4.6 MB/s, malva-wasm 18.0 MB/s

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
| tsv (ffi) | 5.4 MB | — | 2.7 MB | — | — |
| oxc-parser+oxfmt (napi) | 20.3 MB | 7.6 MB | 7.6 MB | 3.7x | 2.8x |
| tsv format (ffi) | 4.1 MB | — | 1.9 MB | 0.7x | 0.7x |
| tsv parse (ffi) | 2.1 MB | — | 948.3 KB | 0.4x | 0.4x |
| tsv (napi) | 5.7 MB | 194.0 KB | 2.8 MB | 1.1x | 1.0x |
| oxc-parser (napi) | 2.9 MB | 25.7 KB | 1.3 MB | 0.5x | 0.5x |
| oxfmt (napi) | 17.4 MB | 7.5 MB | 6.3 MB | 3.2x | 2.3x |
| yuku (napi) | 2.0 MB | 208.6 KB | 689.9 KB | 0.4x | 0.3x |
| rsvelte-fmt (binary) | 9.5 MB | — | 3.8 MB | 1.7x | 1.4x |
| rsvelte compiler (napi) | 18.3 MB | 36.1 KB | 7.6 MB | 3.4x | 2.8x |
| swc (napi) | 9.7 MB | 16.9 KB | 9.3 MB | 1.8x | 3.5x |
| svelte + acorn-typescript parsers (js bundle) | 500.5 KB | — | 124.9 KB | 0.1x | 0.1x |
| prettier + svelte plugin (js bundle) | 2.2 MB | — | 571.5 KB | 0.6x | 0.4x |
| prettier + parsers (js bundle) | 2.2 MB | — | 571.8 KB | 0.6x | 0.4x |

_`vs tsv` divides native rows by `tsv (ffi)` — the binding this runtime benchmarks (FFI under Deno, N-API under Node/Bun), so the same artifact reads a different ratio in the deno and node/bun reports — and wasm and js-bundle rows by `tsv-wasm`, the portable artifact a JS bundle stands beside. `tsv (ffi)` is a C library no JS loads, so against it a native row’s loader JS is counted on one side only. Of tsv's native rows, `tsv (ffi)` and `tsv (napi)` are the profile-guided build the native rows time; `tsv format (ffi)` and `tsv parse (ffi)` are plain builds, sized only. Each size is the whole set a consumer loads: the binary plus a minified bundle of the JS entry beside it (`of which JS`; entries in `benches/js/size_bundles/js_*.ts`), and `vs tsv` compares those totals. Gzipped ≈ the artifact’s wire size (`gzip -c`, system default level; the `tsv (napi)` platform package also ships the `tsv` CLI binary, so its tarball is larger than this row). `vs tsv (gz)` compares gzipped bytes; `vs tsv` compares raw on-disk bytes. The `js bundle` rows are SYNTHESIZED, not shipped: the canonical tools publish no single artifact, so each is a minified, tree-shaken bundle of the minimum one capability needs (`benches/js/size_bundles/`), built by `deno bundle` during this run._

## Comparisons to tsv (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **145.2x** prettier, **141.8x** oxfmt |
| format typescript (5699f) | **51.5x** prettier, **2.60x** oxfmt |
| format css (188f) | **137.7x** prettier, **3.61x** oxfmt |
| parse svelte (2331f) | **11.2x** svelte/compiler, **18.2x** rsvelte-parse |
| parse typescript (5698f) | **6.25x** acorn-typescript, **7.52x** oxc-parser, **0.99x** oxc-parser-raw, **0.99x** yuku, **9.62x** swc |
| parse css (192f) | **2.87x** svelte/compiler, **3.06x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **56.8x** prettier, **8.43x** biome-wasm |
| format typescript (5699f) | **21.5x** prettier, **5.30x** biome-wasm, **1.83x** dprint-wasm |
| format css (188f) | **66.6x** prettier, **10.5x** biome-wasm, **2.71x** malva-wasm |
| parse svelte (2331f) | **6.36x** svelte/compiler |
| parse typescript (5698f) | **3.44x** acorn-typescript, **4.46x** oxc-parser-wasm, **1.19x** yuku-wasm |
| parse css (192f) | **1.66x** svelte/compiler, **1.77x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. oxc-parser-raw is the same native parse as oxc-parser and hands JS the identical tree (byte parity graded per file), but crosses the boundary as a shared buffer that a generated JS deserializer builds the objects from instead of a JSON string — oxc’s `rawTransfer` option. Deserialization is eager and complete before `parseSync` returns, so the row materializes the full tree like tsv’s default rows, by the same kind of transfer: tsv’s rows also cross as a binary buffer (the tape) written straight from the AST and built into objects by a generated decoder, as oxc’s does. Native only. yuku (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to exactly oxc-parser’s length, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.39x, wasm 1.25x | typescript: native 1.40x, wasm 1.19x | css: native 1.34x, wasm 1.19x

## Unstable Rows

1 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| parse/typescript/swc | 3.0% | 3.0% | +0.2% | 6.7% | 24/24 |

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
