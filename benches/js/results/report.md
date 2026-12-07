# tsv benchmark results — cross-runtime

**Generated:** 2026-12-06T23:50:26.220Z

**Runtimes:** deno, node, bun — each runtime’s full report is its `report.<runtime>.{json,md}` sibling.

- `deno` 2.9.8: 98ab4dd7 @ 2026-12-06T21:11:18.752Z (tsv 0.10.0) — corpora e6e8f9111
- `node` 26.13.0: 98ab4dd7 @ 2026-12-06T22:05:58.246Z (tsv 0.10.0) — corpora e6e8f9111
- `bun` 1.4.5: 98ab4dd7 @ 2026-12-06T23:00:41.315Z (tsv 0.10.0) — corpora e6e8f9111
- `conformance` (node, coverage-only): 98ab4dd7 @ 2026-12-06T23:49:24.295Z (tsv 0.10.0)

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64

**Native build:** every native tsv row (FFI under Deno, N-API under Node/Bun) measures a profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which any sibling’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The FFI library's profile is its own: the library itself, in process under Deno through the bench’s own FFI wrapper — every export on every file: the JSON parse, the tape route (the tape export and its decode), parse_internal and format. The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Not measured everywhere:** bun — oxc-parser-wasm, oxc-parser-raw. The implementation behind each row failed to load on the runtime(s) named, so it contributes no measurement there — a row thinner than its neighbours, or missing outright, is a load failure rather than a speed result. The per-runtime report’s `unavailable` carries the impl and the cause.

**Unstable:** 5 per-runtime measurement(s) were not stable, so every ratio through them is unreadable — `parse/typescript/acorn-typescript` node (cv 3.2%, raw 3.0%, drift +0.2%, pass spread 7.0%, n=21); `parse/typescript/oxc-parser-raw` deno (cv 3.3%, raw 3.3%, drift +6.2%, pass spread 0.8%, n=33); `parse/typescript/oxc-parser-raw` node (cv 3.5%, raw 4.0%, drift -2.6%, pass spread 7.1%, n=29); `format/typescript/prettier` deno (cv 2.5%, raw 2.5%, drift -0.4%, pass spread 5.2%, n=23); `format/css/biome-wasm` bun (cv 4.0%, raw 4.0%, drift +5.5%, pass spread 1.8%, n=102). The cell is marked `⚠` in its table. A drift is a cost that moved WHILE the row was measured (the median of the second half of its timings against the first’s — negative: it got faster, still warming up; positive: it got slower, degrading); the cleaned cv cannot see it, and a longer window moves such a row’s answer rather than converging it. A pass spread is how far apart the row’s passes sat — each a fresh process — so a wide one is a level that depends on the process the row was drawn in. Re-run the runtime before reading the row, and read the per-runtime report’s §Unstable Rows for the row’s own detail.

**Within noise:** 7 per-runtime delta(s) are smaller than the two measurements' combined variation, so they are not runtime effects — `parse/svelte/tsv-wasm` deno/bun (0.3% vs 0.8% noise, n=3/3); `parse/svelte/tsv-wasm-internal` node/bun (0.5% vs 0.9% noise, n=3/3); `format/typescript/tsv` deno/node (0.2% vs 0.5% noise, n=3/3); `format/typescript/oxfmt` deno/node (0.7% vs 1.0% noise, n=3/3); `format/css/tsv` deno/node (0.1% vs 0.4% noise, n=3/3); `format/css/oxfmt` deno/node (0.4% vs 1.7% noise, n=3/3); `format/css/oxfmt` deno/bun (1.0% vs 1.5% noise, n=3/3). Read those cells as "no difference". The noise behind each side is the spread of its row's pass means (`entries[].pass_mean_ns` in the per-runtime JSON) where the row was timed in several fresh processes, and its sweep-level `cv` only where it was not — NOT that report's §Unstable Rows, which lists only rows past its own thresholds and so names none of these: a cell lands here whenever the delta is small relative to the noise. `n` counts what each side was read from — passes, or cleaned sweeps for a one-pass sibling — and a side under 3 passes or 10 sweeps is left unclassified rather than called quiet on an estimate that thin. Every pair of runtimes is classified, not only each against the ratio base, and a row named under **Unstable** above is never classified here.

A per-runtime delta on the same row is the signal: same engine, different runtime + binding boundary (Deno → FFI, Node/Bun → N-API). Ratios are vs `deno` (> 1 = faster than deno). A group (or row) flagged `⚠ files …` iterated *different per-runtime intersections* (each runtime times the files all its impls passed preflight on), so a sliver of the ratio can be file-set difference rather than runtime effect.

## parse/svelte

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| svelte/compiler | 1.4 | 1.3 | 1.2 | 0.90x | 0.85x |
| tsv | 16.7 | 16.0 | 14.1 | 0.96x | 0.84x |
| tsv-wasm | 9.0 | 10.3 | 9.1 | 1.14x | 1.00x |
| tsv+locations | 12.0 | 11.5 | 9.3 | 0.96x | 0.77x |
| tsv-wasm+locations | 7.4 | 8.2 | 6.7 | 1.10x | 0.90x |
| tsv-internal | 43.5 | — | — | — | — |
| tsv-wasm-internal | 20.2 | 23.9 | 24.0 | 1.18x | 1.19x |
| rsvelte-parse | 1.0 | 0.9 | 1.2 | 0.98x | 1.29x |
| rsvelte-parse-skip-expr-loc | 1.6 | 1.6 | 2.0 | 0.99x | 1.23x |

## format/svelte

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 0.1 | 0.1 | 0.1 | 0.97x | 1.19x |
| tsv | 11.5 | 11.7 | 11.8 | 1.02x | 1.03x |
| tsv-wasm | 4.7 | 5.5 | 5.4 | 1.17x | 1.15x |
| oxfmt | 0.1 | 0.1 | 0.1 | 0.97x | 1.17x |
| biome-wasm | 0.6 | 0.7 | 0.6 | 1.09x | 1.03x |

## parse/typescript

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| acorn-typescript | 0.6 | 0.5 ⚠ | 0.5 | 0.78x ⚠ | 0.88x |
| tsv | 3.6 | 3.4 | 3.2 | 0.96x | 0.89x |
| tsv-wasm | 2.0 | 2.3 | 2.2 | 1.16x | 1.09x |
| tsv+locations | 2.6 | 2.5 | 2.2 | 0.96x | 0.83x |
| tsv-wasm+locations | 1.7 | 1.8 | 1.6 | 1.11x | 0.99x |
| tsv-internal | 8.4 | — | — | — | — |
| tsv-wasm-internal | 3.9 | 4.7 | 4.8 | 1.19x | 1.22x |
| oxc-parser | 0.5 | 0.5 | 0.9 | 1.00x | 1.83x |
| oxc-parser-wasm | 0.5 | 0.5 | — | 1.03x | — |
| oxc-parser-raw | 2.1 ⚠ | 2.2 ⚠ | — | 1.05x ⚠ | — ⚠ |
| yuku | 4.0 | 3.8 | 3.3 | 0.97x | 0.84x |
| yuku-wasm | 1.9 | 3.2 | 2.8 | 1.71x | 1.51x |
| swc | 0.4 | 0.4 | 0.6 | 0.98x | 1.50x |

## format/typescript

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 0.0 ⚠ | 0.0 | 0.0 | 0.92x ⚠ | 0.97x ⚠ |
| tsv | 2.1 | 2.1 | 2.1 | 1.00x | 1.01x |
| tsv-wasm | 0.9 | 1.1 | 1.1 | 1.17x | 1.16x |
| oxfmt | 0.9 | 0.9 | 0.9 | 0.99x | 1.03x |
| biome-wasm | 0.2 | 0.2 | 0.2 | 1.13x | 1.12x |
| dprint-wasm | 0.5 | 0.6 | 0.7 | 1.19x | 1.23x |

## parse/css

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| svelte/compiler | 51.3 | 52.1 | 26.5 | 1.02x | 0.52x |
| tsv | 136.4 | 130.1 | 117.3 | 0.95x | 0.86x |
| tsv-wasm | 74.8 | 91.1 | 90.1 | 1.22x | 1.20x |
| tsv+locations | 103.6 | 99.4 | 79.7 | 0.96x | 0.77x |
| tsv-wasm+locations | 64.7 | 74.5 | 68.2 | 1.15x | 1.05x |
| tsv-internal | 259.8 | — | — | — | — |
| tsv-wasm-internal | 125.4 | 153.0 | 166.0 | 1.22x | 1.32x |
| postcss | 45.9 | 45.3 | 37.1 | 0.99x | 0.81x |

## format/css

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 1.0 | 1.0 | 1.2 | 0.95x | 1.19x |
| tsv | 133.8 | 133.6 | 137.8 | 1.00x | 1.03x |
| tsv-wasm | 65.0 | 79.4 | 84.2 | 1.22x | 1.30x |
| oxfmt | 31.7 | 31.5 | 32.0 | 1.00x | 1.01x |
| biome-wasm | 6.4 | 7.2 | 7.3 ⚠ | 1.12x | 1.15x ⚠ |
| malva-wasm | 12.4 | 14.1 | 12.1 | 1.14x | 0.98x |
