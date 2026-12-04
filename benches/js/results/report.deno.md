# tsv benchmark results

**Runtime:** deno

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64 · deno 2.9.8

**Corpus kind:** perf — real-world code only (fixture suites excluded)

**Date:** 2026-11-29T04:00:28.744Z — tsv 0.8.1 (3d0f2beb)

**Corpus:** 2331 Svelte (4.4 MB), 5700 TypeScript (27.0 MB), 192 CSS (0.8 MB) — 8223 files, 32.2 MB total

**Corpus snapshot:** [fuzdev/corpora@ee37bdf96](https://github.com/fuzdev/corpora/tree/ee37bdf967161ad4a12527e3dc58ba95209ee13f) — the real-code sources are its collections, vendored at this commit

**By origin:** Svelte 100% third-party by bytes (2331 files, 4.4 MB third-party · 0 files, 0.0 MB the author's own); TypeScript 100% third-party by bytes (5700 files, 27.0 MB third-party · 0 files, 0.0 MB the author's own); CSS 100% third-party by bytes (192 files, 0.8 MB third-party · 0 files, 0.0 MB the author's own)

**Native build:** the native tsv rows (FFI, under Deno) measure the FFI library's profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which this run’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The FFI library's profile is its own: the library itself, in process under Deno through the bench’s own FFI wrapper — every export on every file: the JSON parse, the tape route (the tape export and its decode), parse_internal and format. WASM rows are not profile-guided.

**Sources:** ../corpora/collections/kit/packages/kit/src (316), ../corpora/collections/svelte/packages/svelte/src (416), ../corpora/collections/svelte.dev/apps/svelte.dev/src (153), ../corpora/collections/svelte.dev/packages/repl/src (55), ../corpora/collections/svelte.dev/packages/site-kit/src (75), ../corpora/collections/flowbite-svelte/src/lib (359), ../corpora/collections/layerchart/packages/layerchart/src (656), ../corpora/collections/layercake/src (273), ../corpora/collections/svelte-ux/packages/svelte-ux/src (299), ../corpora/collections/svelte-maplibre/src (168), ../corpora/collections/language-tools/packages/language-server/src (88), ../corpora/collections/language-tools/packages/svelte2tsx/src (68), ../corpora/collections/language-tools/packages/typescript-plugin/src (26), ../corpora/collections/language-tools/packages/svelte-vscode/src (26), ../corpora/collections/language-tools/packages/svelte-check/src (6), ../corpora/collections/language-tools/packages/load-config/src (1), ../corpora/collections/bits-ui/packages/bits-ui/src/lib (507), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/ui (461), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/hooks (2), ../corpora/collections/shadcn-svelte/docs/src/lib/registry/lib (3), ../corpora/collections/shadcn-svelte/packages/cli/src (49), ../corpora/collections/shadcn-svelte/packages/primitives/src (49), ../corpora/collections/skeleton/packages/skeleton/src (27), ../corpora/collections/skeleton/packages/skeleton-common/src (27), ../corpora/collections/skeleton/packages/skeleton-svelte/src (449), ../corpora/collections/skeleton/packages/cli/src (37), ../corpora/collections/xyflow/packages/svelte/src/lib (129), ../corpora/collections/xyflow/packages/svelte/src/styles (2), ../corpora/collections/xyflow/packages/system/src (49), ../corpora/collections/threlte/packages/core/src/lib (62), ../corpora/collections/threlte/packages/extras/src/lib (278), ../corpora/collections/threlte/packages/flex/src/lib (20), ../corpora/collections/threlte/packages/rapier/src/lib (42), ../corpora/collections/threlte/packages/studio/src/lib (105), ../corpora/collections/threlte/packages/theatre/src/lib (40), ../corpora/collections/threlte/packages/xr/src/lib (55), ../corpora/collections/runed/packages/runed/src/lib (105), ../corpora/collections/daisyui/packages/daisyui/src (72), ../corpora/collections/open-props/src/extra (16), ../corpora/collections/open-props/src/props.highlights.css (1), ../corpora/collections/open-props/src/props.layouts.css (1), ../corpora/collections/open-props/src/props.shadows.dark.css (1), ../corpora/collections/open-props/src/props.shadows.light.css (1), ../corpora/collections/open-props/src/props.supports.css (1), ../corpora/collections/open-props/docsite/index.css (1), ../corpora/collections/open-props/docsite/color-copy.css (1), ../corpora/collections/open-props/docsite/palette-playground.css (1), ../corpora/collections/open-props/docsite/syntax-highlight.css (1), ../corpora/collections/open-props/docsite/js (11), ../corpora/collections/typescript-parser/src/compiler/parser.ts (1), ../corpora/collections/storybook/code/addons/docs/src/csf-plugin (6), ../corpora/collections/storybook/code/core/src (1361), ../corpora/collections/storybook/code/lib/cli-storybook/src (151), ../corpora/collections/storybook/code/lib/codemod/src (11), ../corpora/collections/storybook/code/lib/core-webpack/src (12), ../corpora/collections/storybook/code/lib/create-storybook/src (81), ../corpora/collections/storybook/code/lib/eslint-plugin/src (49), ../corpora/collections/continue/core (602), ../corpora/collections/continue/extensions/cli (349), benches/js/.cache/svelte_styles (9)

**Versions:** svelte@5.57.3, acorn@8.19.0, acorn-typescript@1.0.13, prettier@3.9.10, prettier-plugin-svelte@4.1.1, oxc-parser@0.156.0, @oxc-parser/binding-wasm32-wasi@0.142.0, oxfmt@0.75.0, yuku-parser@0.19.0, @biomejs/wasm-bundler@2.6.4, @dprint/typescript@0.96.1, dprint-plugin-malva@0.16.0, dprint-plugin-markup@0.27.6, postcss@8.5.32, @rsvelte/fmt@0.7.25, @rsvelte/vite-plugin-svelte-native@0.3.17 (targets svelte@5.57.1), @swc/core@1.16.21

**Methodology:** Single-threaded — every implementation formats/parses one file at a time, measured sequentially with no cross-file parallelism. One timed iteration is one full sweep over the group’s iterated file set, so the absolute columns (sweeps/sec, p50–p99, min/max) are per-sweep, not per-file — divide by the group’s file count (the Files lines / `(Mf)` annotations) for per-file figures; ratios and MB/s are denominated consistently either way. This is single-core throughput, not the multi-core batch throughput a CLI gets formatting many files at once.

**Isolation:** every row is timed in a process of its own that loads that row’s engine and nothing else measured, 3 times over (passes), each pass taking a group’s rows in a different order; a row’s statistics pool its passes. Two fresh processes of the same row sat 0.5% apart at the median, 2.3% at the 95th percentile and 6.7% at most (141 pass pairs) — a ratio inside that is not a difference this run measured.

## parse/svelte

| Task Name                   | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| --------------------------- | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler             | 1.45       | 24  | 689.77   | 697.40   | 702.02   | 703.16   | 703.90   | 677.85   | 704.08   | baseline                     | baseline |
| tsv                         | 16.37      | 239 | 61.03    | 61.40    | 62.02    | 62.36    | 71.50    | 60.26    | 71.78    | 11.3x                        | 11.3x    |
| tsv-wasm                    | 8.84       | 133 | 113.04   | 113.64   | 114.21   | 114.36   | 114.49   | 111.93   | 116.13   | 6.11x                        | 6.10x    |
| tsv+locations               | 11.80      | 177 | 84.67    | 85.25    | 85.68    | 86.00    | 86.36    | 83.44    | 86.62    | 8.16x                        | 8.15x    |
| tsv-wasm+locations          | 7.21       | 109 | 138.52   | 139.06   | 139.60   | 139.86   | 140.30   | 137.69   | 141.01   | 4.98x                        | 4.98x    |
| tsv-internal                | 42.78      | 618 | 23.35    | 23.51    | 23.68    | 23.84    | 24.14    | 22.98    | 24.94    | 29.6x                        | 29.5x    |
| tsv-wasm-internal           | 19.72      | 259 | 50.75    | 51.04    | 51.33    | 51.63    | 52.02    | 50.20    | 52.31    | 13.6x                        | 13.6x    |
| rsvelte-parse               | 0.95       | 23  | 1057.93  | 1060.79  | 1062.27  | 1064.91  | 1067.89  | 1051.57  | 1068.65  | 0.65x                        | 0.65x    |
| rsvelte-parse-skip-expr-loc | 1.63       | 27  | 613.77   | 616.54   | 617.88   | 618.40   | 618.54   | 610.46   | 618.58   | 1.12x                        | 1.12x    |

**Files (intersection):** 2331

**Throughput:** svelte/compiler 6.3 MB/s, tsv 71.7 MB/s, tsv-wasm 38.7 MB/s, tsv+locations 51.7 MB/s, tsv-wasm+locations 31.6 MB/s, tsv-internal 187.4 MB/s, tsv-wasm-internal 86.4 MB/s, rsvelte-parse 4.1 MB/s, rsvelte-parse-skip-expr-loc 7.1 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.6x tsv-internal, tsv-wasm 2.2x tsv-wasm-internal

## format/svelte

| Task Name  | sweeps/sec | n   | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | --- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier   | 0.09       | 24  | 10.53   | 10.61   | 10.64   | 10.68   | 10.70   | 10.41   | 10.70   | baseline              | baseline |
| tsv        | 11.38      | 156 | 0.09    | 0.09    | 0.09    | 0.09    | 0.09    | 0.09    | 0.09    | 120.0x                | 119.9x   |
| tsv-wasm   | 4.68       | 72  | 0.21    | 0.21    | 0.22    | 0.22    | 0.22    | 0.21    | 0.22    | 49.3x                 | 49.3x    |
| oxfmt      | 0.09       | 24  | 10.67   | 10.71   | 10.75   | 10.77   | 10.80   | 10.57   | 10.80   | 0.99x                 | 0.99x    |
| biome-wasm | 0.49       | 24  | 2.06    | 2.07    | 2.07    | 2.08    | 2.10    | 2.04    | 2.10    | 5.12x                 | 5.11x    |

**Files (intersection):** 2329

**Throughput:** prettier 0.4 MB/s, tsv 49.8 MB/s, tsv-wasm 20.5 MB/s, oxfmt 0.4 MB/s, biome-wasm 2.1 MB/s

**Coverage:** prettier 2331/2331 (100%), tsv 2331/2331 (100%), tsv-wasm 2331/2331 (100%), oxfmt 2331/2331 (100%), biome-wasm 2329/2331 (99%)

**Omitted from every row's timed set:** 2 of 2331 files, 0.1% of the group's bytes (0.1% of its files) — by row: biome-wasm 2 (2 unsupported_syntax). Each is a reviewed entry in `lib/perf_omit.ts`.

**Coverage-only (not timed):** markup-fmt-wasm 2267/2331 (97%) — it rejects valid Svelte in the real corpus (a quoted `style` attribute whose value is no declaration list, some inline arrow-function event handlers), and a file any timed row rejects leaves every row’s timed set; rsvelte-fmt 2331/2331 (100%) — no in-process API, so a timed row would measure process spawn rather than format work. These are accept rates, not speeds.

## parse/typescript

| Task Name          | sweeps/sec | n   | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs acorn-typescript (speedup) | by p50   |
| ------------------ | ---------- | --- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ----------------------------- | -------- |
| acorn-typescript   | 0.58       | 24  | 1712.53  | 1716.13  | 1721.49  | 1726.40  | 1730.43  | 1695.92  | 1731.45  | baseline                      | baseline |
| tsv                | 3.55       | 54  | 281.69   | 282.22   | 282.54   | 282.70   | 282.84   | 278.94   | 282.91   | 6.08x                         | 6.08x    |
| tsv-wasm           | 1.98       | 30  | 504.17   | 505.74   | 507.03   | 507.71   | 508.74   | 502.21   | 509.09   | 3.39x                         | 3.40x    |
| tsv+locations      | 2.57       | 38  | 389.88   | 391.03   | 392.43   | 392.65   | 395.00   | 385.88   | 395.46   | 4.39x                         | 4.39x    |
| tsv-wasm+locations | 1.64       | 27  | 608.56   | 609.87   | 610.76   | 610.91   | 611.10   | 604.04   | 611.17   | 2.82x                         | 2.81x    |
| tsv-internal       | 8.30       | 125 | 120.51   | 120.91   | 121.32   | 121.67   | 122.11   | 119.13   | 122.24   | 14.2x                         | 14.2x    |
| tsv-wasm-internal  | 3.86       | 60  | 259.29   | 259.81   | 260.26   | 260.47   | 261.07   | 257.05   | 261.14   | 6.61x                         | 6.60x    |
| oxc-parser         | 0.53       | 23  | 1893.38  | 1903.57  | 1908.18  | 1910.07  | 1918.51  | 1875.63  | 1920.95  | 0.90x                         | 0.90x    |
| oxc-parser-wasm    | 0.47       | 24  | 2123.84  | 2137.16  | 2146.51  | 2150.88  | 2154.58  | 2102.95  | 2155.47  | 0.80x                         | 0.81x    |
| oxc-parser-raw     | 1.91       | 30  | 526.19   | 536.34   | 540.92   | 541.64   | 543.05   | 504.33   | 543.42   | 3.26x                         | 3.25x    |
| yuku-parser        | 1.47       | 18  | 685.14   | 692.01   | 697.20   | 698.97   | 700.50   | 632.46   | 700.89   | 2.51x                         | 2.50x    |
| yuku-parser-wasm   | 1.72       | 24  | 588.66   | 599.68   | 603.18   | 606.40   | 607.06   | 529.58   | 607.15   | 2.95x                         | 2.91x    |
| swc                | 0.41       | 24  | 2429.52  | 2435.76  | 2438.90  | 2441.52  | 2444.28  | 2405.84  | 2444.98  | 0.71x                         | 0.70x    |

**Files (intersection):** 5698

**Throughput:** acorn-typescript 15.8 MB/s, tsv 95.9 MB/s, tsv-wasm 53.5 MB/s, tsv+locations 69.2 MB/s, tsv-wasm+locations 44.4 MB/s, tsv-internal 223.9 MB/s, tsv-wasm-internal 104.1 MB/s, oxc-parser 14.3 MB/s, oxc-parser-wasm 12.7 MB/s, oxc-parser-raw 51.4 MB/s, yuku-parser 39.6 MB/s, yuku-parser-wasm 46.5 MB/s, swc 11.1 MB/s

**Coverage:** acorn-typescript 5698/5700 (99%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), tsv+locations 5700/5700 (100%), tsv-wasm+locations 5700/5700 (100%), tsv-internal 5700/5700 (100%), tsv-wasm-internal 5700/5700 (100%), oxc-parser 5700/5700 (100%), oxc-parser-wasm 5700/5700 (100%), oxc-parser-raw 5700/5700 (100%), yuku-parser 5700/5700 (100%), yuku-parser-wasm 5700/5700 (100%), swc 5699/5700 (99%)

**Omitted from every row's timed set:** 2 of 5700 files, 0.1% of the group's bytes (0.0% of its files) — by row: acorn-typescript 2 (2 tool_limit); swc 1 (1 tool_limit). Each is a reviewed entry in `lib/perf_omit.ts`.

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 2.3x tsv-internal, tsv-wasm 1.9x tsv-wasm-internal

## format/typescript

| Task Name   | sweeps/sec | n  | p50 (s) | p75 (s) | p90 (s) | p95 (s) | p99 (s) | min (s) | max (s) | vs prettier (speedup) | by p50   |
| ----------- | ---------- | -- | ------- | ------- | ------- | ------- | ------- | ------- | ------- | --------------------- | -------- |
| prettier    | 0.05       | 23 | 20.81   | 20.89   | 20.94   | 20.96   | 21.01   | 20.50   | 21.02   | baseline              | baseline |
| tsv         | 2.11       | 33 | 0.47    | 0.48    | 0.48    | 0.48    | 0.48    | 0.47    | 0.48    | 43.8x                 | 43.8x    |
| tsv-wasm    | 0.93       | 24 | 1.08    | 1.08    | 1.08    | 1.08    | 1.08    | 1.07    | 1.08    | 19.3x                 | 19.3x    |
| oxfmt       | 0.86       | 22 | 1.16    | 1.18    | 1.19    | 1.19    | 1.20    | 1.13    | 1.20    | 17.9x                 | 17.9x    |
| biome-wasm  | 0.13       | 24 | 7.58    | 7.60    | 7.62    | 7.63    | 7.68    | 7.53    | 7.70    | 2.74x                 | 2.75x    |
| dprint-wasm | 0.17       | 24 | 5.73    | 5.77    | 5.78    | 5.78    | 5.78    | 5.72    | 5.78    | 3.63x                 | 3.63x    |

**Files (intersection):** 5699

**Throughput:** prettier 1.3 MB/s, tsv 56.9 MB/s, tsv-wasm 25.1 MB/s, oxfmt 23.2 MB/s, biome-wasm 3.6 MB/s, dprint-wasm 4.7 MB/s

**Coverage:** prettier 5700/5700 (100%), tsv 5700/5700 (100%), tsv-wasm 5700/5700 (100%), oxfmt 5700/5700 (100%), biome-wasm 5699/5700 (99%), dprint-wasm 5700/5700 (100%)

**Omitted from every row's timed set:** 1 of 5700 files, 0.0% of the group's bytes (0.0% of its files) — by row: biome-wasm 1 (1 harness_path_threading). Each is a reviewed entry in `lib/perf_omit.ts`.

## parse/css

| Task Name          | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs svelte/compiler (speedup) | by p50   |
| ------------------ | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | ---------------------------- | -------- |
| svelte/compiler    | 50.94      | 766  | 19.55    | 19.95    | 20.24    | 20.33    | 20.68    | 18.84    | 21.11    | baseline                     | baseline |
| tsv                | 134.14     | 1620 | 7.44     | 7.58     | 7.69     | 7.84     | 8.07     | 7.36     | 8.37     | 2.63x                        | 2.63x    |
| tsv-wasm           | 74.45      | 1017 | 13.43    | 13.55    | 13.68    | 13.82    | 14.12    | 13.23    | 15.29    | 1.46x                        | 1.46x    |
| tsv+locations      | 101.86     | 1379 | 9.81     | 9.96     | 10.52    | 10.69    | 10.90    | 9.49     | 11.57    | 2.00x                        | 1.99x    |
| tsv-wasm+locations | 63.00      | 937  | 15.86    | 16.00    | 16.14    | 16.21    | 16.56    | 15.49    | 16.95    | 1.24x                        | 1.23x    |
| tsv-internal       | 251.18     | 3348 | 3.98     | 3.99     | 4.03     | 4.05     | 4.15     | 3.94     | 4.30     | 4.93x                        | 4.91x    |
| tsv-wasm-internal  | 120.03     | 1686 | 8.31     | 8.40     | 8.44     | 8.47     | 8.58     | 8.24     | 8.73     | 2.36x                        | 2.35x    |
| postcss            | 45.85      | 578  | 21.84    | 22.10    | 22.93    | 23.12    | 23.56    | 21.45    | 24.03    | 0.90x                        | 0.89x    |

**Files (intersection):** 192

**Throughput:** svelte/compiler 39.6 MB/s, tsv 104.4 MB/s, tsv-wasm 57.9 MB/s, tsv+locations 79.2 MB/s, tsv-wasm+locations 49.0 MB/s, tsv-internal 195.4 MB/s, tsv-wasm-internal 93.4 MB/s, postcss 35.7 MB/s

**Transfer overhead** (parse_ns / internal_ns, higher = more cost): tsv 1.9x tsv-internal, tsv-wasm 1.6x tsv-wasm-internal

## format/css

| Task Name  | sweeps/sec | n    | p50 (ms) | p75 (ms) | p90 (ms) | p95 (ms) | p99 (ms) | min (ms) | max (ms) | vs prettier (speedup) | by p50   |
| ---------- | ---------- | ---- | -------- | -------- | -------- | -------- | -------- | -------- | -------- | --------------------- | -------- |
| prettier   | 1.01       | 24   | 986.68   | 1014.50  | 1029.43  | 1035.41  | 1039.40  | 964.46   | 1040.44  | baseline              | baseline |
| tsv        | 133.94     | 1795 | 7.46     | 7.52     | 7.60     | 7.65     | 7.79     | 7.38     | 11.48    | 133.3x                | 132.3x   |
| tsv-wasm   | 65.32      | 911  | 15.32    | 15.38    | 15.49    | 15.55    | 15.76    | 15.11    | 16.02    | 65.0x                 | 64.4x    |
| oxfmt      | 29.04      | 434  | 34.52    | 35.08    | 35.56    | 35.74    | 36.54    | 32.17    | 38.83    | 28.9x                 | 28.6x    |
| biome-wasm | 5.73       | 71   | 174.22   | 175.50   | 179.49   | 181.90   | 182.73   | 172.66   | 184.48   | 5.70x                 | 5.66x    |
| malva-wasm | 12.49      | 177  | 80.04    | 80.37    | 80.70    | 80.98    | 81.27    | 79.48    | 81.50    | 12.4x                 | 12.3x    |

**Files (intersection):** 188

**Throughput:** prettier 0.7 MB/s, tsv 97.9 MB/s, tsv-wasm 47.8 MB/s, oxfmt 21.2 MB/s, biome-wasm 4.2 MB/s, malva-wasm 9.1 MB/s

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
| tsv (ffi) | 5.4 MB | 2.6 MB | — | — |
| oxc-parser+oxfmt (napi) | 11.3 MB | 4.7 MB | 2.1x | 1.8x |
| tsv format (ffi) | 3.8 MB | 1.8 MB | 0.7x | 0.7x |
| tsv parse (ffi) | 2.0 MB | 920.2 KB | 0.4x | 0.4x |
| tsv (napi) | 5.4 MB | 2.7 MB | 1.0x | 1.0x |
| oxc-parser (napi) | 2.2 MB | 906.0 KB | 0.4x | 0.3x |
| oxfmt (napi) | 9.1 MB | 3.8 MB | 1.7x | 1.4x |
| yuku-parser (napi) | 692.2 KB | 287.7 KB | 0.1x | 0.1x |
| rsvelte-fmt (binary) | 9.1 MB | 3.6 MB | 1.7x | 1.4x |
| rsvelte compiler (napi) | 17.8 MB | 7.5 MB | 3.3x | 2.8x |
| swc (napi) | 10.7 MB | 10.3 MB | 2.0x | 3.9x |
| svelte + acorn-typescript parsers (js bundle) | 500.5 KB | 124.9 KB | 0.2x | 0.1x |
| prettier + svelte plugin (js bundle) | 2.2 MB | 567.4 KB | 0.7x | 0.5x |
| prettier + parsers (js bundle) | 2.2 MB | 567.5 KB | 0.7x | 0.5x |

_`vs tsv` divides native rows by `tsv (ffi)` — the binding this runtime benchmarks (FFI under Deno, N-API under Node/Bun), so the same artifact reads a different ratio in the deno and node/bun reports — and wasm and js-bundle rows by `tsv-wasm`, the portable artifact a JS bundle stands beside. Of tsv's native rows, `tsv (ffi)` and `tsv (napi)` are the profile-guided build the native rows time; `tsv format (ffi)` and `tsv parse (ffi)` are plain builds, sized only. Gzipped ≈ the artifact’s wire size (`gzip -c`, system default level; the `tsv (napi)` platform package also ships the `tsv` CLI binary, so its tarball is larger than this row). `vs tsv (gz)` compares gzipped bytes; `vs tsv` compares raw on-disk bytes. The `js bundle` rows are SYNTHESIZED, not shipped: the canonical tools publish no single artifact, so each is a minified, tree-shaken bundle of the minimum one capability needs (`benches/js/size_bundles/`), built by `deno bundle` during this run._

## Comparisons to tsv (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **120.0x** prettier, **121.5x** oxfmt |
| format typescript (5699f) | **43.8x** prettier, **2.45x** oxfmt |
| format css (188f) | **133.3x** prettier, **4.61x** oxfmt |
| parse svelte (2331f) | **11.3x** svelte/compiler, **17.3x** rsvelte-parse |
| parse typescript (5698f) | **6.08x** acorn-typescript, **6.73x** oxc-parser, **1.86x** oxc-parser-raw, **2.42x** yuku-parser, **8.62x** swc |
| parse css (192f) | **2.63x** svelte/compiler, **2.93x** postcss |

## Comparisons to tsv-wasm (speedup)

| Benchmark | Comparisons |
| --- | --- |
| format svelte (2329f) | **49.3x** prettier, **9.63x** biome-wasm |
| format typescript (5699f) | **19.3x** prettier, **7.05x** biome-wasm, **5.34x** dprint-wasm |
| format css (188f) | **65.0x** prettier, **11.4x** biome-wasm, **5.23x** malva-wasm |
| parse svelte (2331f) | **6.11x** svelte/compiler |
| parse typescript (5698f) | **3.39x** acorn-typescript, **4.22x** oxc-parser-wasm, **1.15x** yuku-parser-wasm |
| parse css (192f) | **1.46x** svelte/compiler, **1.62x** postcss |

_`Nx` is speedup — self is N× faster than the named opponent. `(Mf)` is the self impl's iterated count (per-group intersection in default mode; per-impl success set in `BENCH_MODE=union`). Parse canonical: svelte/compiler for svelte + css, acorn-typescript for typescript — each named by its own row. Format groups include parse time — each formatter parses internally. oxfmt formats JS/TS and CSS natively; only its svelte row routes through its bundled prettier (+ svelte plugin, with the embedded `<script>` formatted natively), so `tsv` vs `oxfmt` is native-vs-native on typescript and css, and the svelte ratio is a prettier-pipeline number in oxfmt packaging. The canonical parse baselines carry `loc` where tsv’s default rows carry none: acorn-typescript runs with `locations: true` (Svelte’s configuration of acorn), so every node has one; svelte/compiler emits Svelte’s own sparse `loc` (acorn-parsed nodes plus `name_loc`); `parseCss` emits none. So on typescript and svelte the parse cells compare a span-only tree against a loc-bearing one. The read with `loc` on both sides is the `+locations` rows’ cells against the canonical baseline in those two groups’ tables — the span-only parse plus `{locations: true}`’s cost, acorn-exact on typescript, and on svelte a superset of Svelte’s `loc` (every positioned object). oxc-parser (native and wasm) serializes the AST to JSON in Rust and deserializes it in JS — eager full-tree materialization like tsv/tsv-wasm, whose rows cross as a binary tape decoded in JS rather than a JSON string, so the cells match in product but not in transfer; both ASTs are span-only (`start`/`end`, no per-node `loc`), and oxc’s writes out default-valued fields tsv omits, so its tree is the larger of the two. oxc-parser-raw is the same native parse as oxc-parser and hands JS the identical tree (byte parity graded per file), but crosses the boundary as a shared buffer that a generated JS deserializer builds the objects from instead of a JSON string — oxc’s undocumented `experimentalRawTransfer`. Deserialization is eager and complete before `parseSync` returns, so the row materializes the full tree like tsv’s default rows, by the same kind of transfer: tsv’s rows also cross as a binary buffer (the tape) written straight from the AST and built into objects by a generated decoder, as oxc’s does. Native only, and absent under Bun, where oxc does not support raw transfer. yuku-parser (native and wasm) decodes a binary AST buffer into JS objects — the kind of transfer tsv’s default rows take too (a binary tape and a generated decoder), and full eager materialization like theirs (verified: no lazy accessors survive, and the tree serializes to within 3 bytes of oxc-parser, so it is span-only like oxc and like tsv’s own rows), but its `parse()` is lazy, so the bench reads `.program` to force it — an unforced row would report a throughput for a tree nobody built. swc parses to its own AST dialect (root `Module`, `span` rather than `loc`, `Ts`-prefixed kinds) — like tsv’s default rows it serializes, crosses and materializes the whole tree (as JSON, where tsv crosses a binary tape), while the tree it produces is neither tsv’s span-only wire nor the acorn shape `{locations: true}` returns, so the cell matches in tier only. rsvelte-parse returns a compact JSON string the caller parses — serialize + boundary + `JSON.parse`, a full-tree materialization like tsv’s default rows, which cross as a binary tape decoded in JS instead — but not the same payload: it carries Svelte’s own wire, `loc` on the acorn-parsed nodes plus `name_loc`, where `tsv` carries no `loc` at all and its `+locations` sibling a `loc` on every node, so neither tsv row is payload-matched to it and this cell carries the `loc` on rsvelte’s side. Its `skipExpressionLoc` variant is deliberately not compared: that reduction is not tsv’s span-only wire either. postcss is the JS parser behind prettier’s CSS printer, i.e. behind the `format/css` baseline — a JS-vs-native read like prettier’s own, not a same-tier one; it is the only third-party engine available on `parse/css`, since none of the Rust CSS tools considered exposes a parse call to JS (Lightning CSS hands a tree to a visitor only mid-transform, Biome surfaces no parser, malva is a formatter, swc’s CSS package exposes only minify/transform). Not payload-matched either: it keeps selectors as strings where `parseCss` (and so tsv) parses them into selector nodes — 0.38× tsv’s node count and at most 0.56× tsv’s span-only JSON bytes on the perf corpus, though the `source` positions and `raws` on every node leave it about as many JS objects as `parseCss` builds. malva-wasm is dprint’s CSS plugin running over the same `@dprint/formatter` wasm host as dprint-wasm — a same-tier wasm-vs-wasm read, and with biome-wasm the only other engine on `format/css`. tsv-internal/tsv-wasm-internal are parse-only (no JS materialization) and have no counterpart row — oxc always serializes to cross into JS (experimentalLazy is setup-dominated), and yuku’s lazy parse() has already serialized to a binary buffer, the step tsv’s default rows pay inside their transfer, so neither is the same tier._

**What `{locations: true}` costs over the default** (each binding's `+locations` mean / its default row's mean, higher = more cost; `+locations` = the default parse with `loc` on every node built in JS as its tape is decoded, line table included — the packages' `{locations: true}`): svelte: native 1.39x, wasm 1.23x | typescript: native 1.38x, wasm 1.20x | css: native 1.32x, wasm 1.18x

## Unstable Rows

1 timed row(s) were not stable: a cv past 10% (std_dev / mean — `cv` after outlier removal; `cv (raw)` before it, which counts only under 30 raw samples a pass, where one deviant sweep is a real share of the row), a drift past 5% (within one pass, the median of the second half of the timings against the first's — a cost that moved WHILE the row was measured, which the cleaned cv cannot see: a second mode is deleted or blended, not reported; the row's worst pass is shown), or a pass spread past 5% (the row's slowest pass mean over its fastest — each pass is a fresh process, so this is a level that depends on the process the row was drawn in). The drift's sign names the mechanism: negative means the row got FASTER while measured (still warming up — under-warmed), positive means it got slower (degrading — a leak, a heap tipping over, thermal). Every `Nx` involving one of these divides a mean that may be neither mode — read it as approximate, and re-run before drawing a conclusion from it; a longer window does not converge a drifting row, it moves the answer.

| Row | cv | cv (raw) | drift | pass spread | samples (cleaned/raw) |
| --- | ---: | ---: | ---: | ---: | ---: |
| parse/typescript/yuku-parser-wasm | 5.2% | 5.3% | +0.8% | 6.7% | 24/27 |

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
