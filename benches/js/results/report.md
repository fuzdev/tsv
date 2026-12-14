# tsv benchmark results — cross-runtime

**Generated:** 2026-12-14T21:01:28.976Z

**Runtimes:** deno, node, bun — each runtime’s full report is its `report.<runtime>.{json,md}` sibling.

- `deno` 2.9.8: 5d661fb7 @ 2026-12-14T12:32:14.031Z (tsv 0.12.0) — corpora 6400a41c7
- `node` 26.13.0: 5d661fb7 @ 2026-12-14T13:26:34.110Z (tsv 0.12.0) — corpora 6400a41c7
- `bun` 1.4.5: 5d661fb7 @ 2026-12-14T14:21:19.280Z (tsv 0.12.0) — corpora 6400a41c7
- `conformance` (node, coverage-only): 615f4a32 @ 2026-12-14T21:00:25.376Z (tsv 0.12.0)

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64

**Native build:** every native tsv row (FFI under Deno, N-API under Node/Bun) measures a profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which any sibling’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The FFI library's profile is its own: the library itself, in process under Deno through the bench’s own FFI wrapper — every export on every file: the JSON parse, the tape route (the tape export and its decode), parse_internal and format. The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Not measured everywhere:** bun — oxc-parser-wasm, oxc-parser-raw. The implementation behind each row failed to load on the runtime(s) named, so it contributes no measurement there — a row thinner than its neighbours, or missing outright, is a load failure rather than a speed result. The per-runtime report’s `unavailable` carries the impl and the cause.

**Unstable:** 2 per-runtime measurement(s) were not stable, so every ratio through them is unreadable — `parse/typescript/acorn-typescript` deno (cv 2.4%, raw 2.4%, drift +0.9%, pass spread 5.3%, n=24); `format/typescript/dprint-wasm` node (cv 2.7%, raw 2.6%, drift -0.4%, pass spread 5.7%, n=22). The cell is marked `⚠` in its table. A drift is a cost that moved WHILE the row was measured (the median of the second half of its timings against the first’s — negative: it got faster, still warming up; positive: it got slower, degrading); the cleaned cv cannot see it, and a longer window moves such a row’s answer rather than converging it. A pass spread is how far apart the row’s passes sat — each a fresh process — so a wide one is a level that depends on the process the row was drawn in. Re-run the runtime before reading the row, and read the per-runtime report’s §Unstable Rows for the row’s own detail.

**Within noise:** 8 per-runtime delta(s) are smaller than the two measurements' combined variation, so they are not runtime effects — `parse/svelte/tsv-wasm` deno/bun (0.2% vs 1.0% noise, n=3/3); `format/svelte/tsv` node/bun (0.2% vs 0.4% noise, n=3/3); `format/svelte/biome-wasm` deno/bun (1.1% vs 1.4% noise, n=3/3); `parse/typescript/oxc-parser` deno/node (0.0% vs 1.1% noise, n=3/3); `format/typescript/tsv` node/bun (0.2% vs 0.4% noise, n=3/3); `format/typescript/oxfmt` deno/node (1.4% vs 1.7% noise, n=3/3); `format/css/prettier` deno/node (1.5% vs 2.5% noise, n=3/3); `format/css/oxfmt` deno/bun (0.3% vs 0.8% noise, n=3/3). Read those cells as "no difference". The noise behind each side is the spread of its row's pass means (`entries[].pass_mean_ns` in the per-runtime JSON) where the row was timed in several fresh processes, and its sweep-level `cv` only where it was not — NOT that report's §Unstable Rows, which lists only rows past its own thresholds and so names none of these: a cell lands here whenever the delta is small relative to the noise. `n` counts what each side was read from — passes, or cleaned sweeps for a one-pass sibling — and a side under 3 passes or 10 sweeps is left unclassified rather than called quiet on an estimate that thin. Every pair of runtimes is classified, not only each against the ratio base, and a row named under **Unstable** above is never classified here.

A per-runtime delta on the same row is the signal: same engine, different runtime + binding boundary (Deno → FFI, Node/Bun → N-API). Ratios are vs `deno` (> 1 = faster than deno). A group (or row) flagged `⚠ files …` iterated *different per-runtime intersections* (each runtime times the files all its impls passed preflight on), so a sliver of the ratio can be file-set difference rather than runtime effect.

## parse/svelte

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| svelte/compiler | 1.4 | 1.3 | 1.2 | 0.90x | 0.85x |
| tsv | 17.9 | 17.4 | 15.1 | 0.97x | 0.84x |
| tsv-wasm | 9.9 | 11.2 | 9.9 | 1.13x | 1.00x |
| tsv+locations | 12.7 | 12.4 | 9.8 | 0.98x | 0.77x |
| tsv-wasm+locations | 8.0 | 8.7 | 7.1 | 1.09x | 0.90x |
| tsv-internal | 44.4 | — | — | — | — |
| tsv-wasm-internal | 20.5 | 24.4 | 25.0 | 1.19x | 1.22x |
| rsvelte-parse | 1.0 | 0.9 | 1.3 | 0.97x | 1.30x |
| rsvelte-parse-skip-expr-loc | 1.7 | 1.6 | 2.0 | 0.98x | 1.22x |

## format/svelte

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 0.1 | 0.1 | 0.1 | 0.95x | 1.16x |
| tsv | 12.9 | 13.3 | 13.3 | 1.03x | 1.03x |
| tsv-wasm | 5.1 | 6.1 | 5.9 | 1.18x | 1.16x |
| oxfmt | 0.1 | 0.1 | 0.1 | 0.97x | 1.16x |
| biome-wasm | 0.6 | 0.7 | 0.6 | 1.09x | 1.01x |

## parse/typescript

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| acorn-typescript | 0.6 ⚠ | 0.5 | 0.5 | 0.79x ⚠ | 0.87x ⚠ |
| tsv | 3.9 | 3.8 | 3.4 | 0.97x | 0.88x |
| tsv-wasm | 2.2 | 2.5 | 2.4 | 1.15x | 1.08x |
| tsv+locations | 2.8 | 2.7 | 2.3 | 0.97x | 0.84x |
| tsv-wasm+locations | 1.8 | 2.0 | 1.8 | 1.10x | 0.98x |
| tsv-internal | 8.8 | — | — | — | — |
| tsv-wasm-internal | 4.1 | 4.9 | 5.1 | 1.19x | 1.24x |
| oxc-parser | 0.5 | 0.5 | 0.9 | 1.00x | 1.80x |
| oxc-parser-wasm | 0.5 | 0.5 | — | 1.02x | — |
| oxc-parser-raw | 2.1 | 2.3 | — | 1.09x | — |
| yuku | 4.0 | 3.9 | 3.3 | 0.97x | 0.83x |
| yuku-wasm | 1.9 | 3.2 | 2.9 | 1.71x | 1.53x |
| swc | 0.4 | 0.4 | 0.6 | 0.97x | 1.50x |

## format/typescript

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 0.0 | 0.0 | 0.0 | 0.90x | 0.97x |
| tsv | 2.4 | 2.4 | 2.4 | 1.01x | 1.01x |
| tsv-wasm | 1.0 | 1.2 | 1.2 | 1.18x | 1.14x |
| oxfmt | 0.9 | 0.9 | 0.9 | 0.99x | 1.01x |
| biome-wasm | 0.2 | 0.2 | 0.2 | 1.12x | 1.12x |
| dprint-wasm | 0.5 | 0.6 ⚠ | 0.7 | 1.15x ⚠ | 1.24x |

## parse/css

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| svelte/compiler | 51.2 | 52.7 | 26.8 | 1.03x | 0.52x |
| tsv | 145.9 | 139.0 | 125.8 | 0.95x | 0.86x |
| tsv-wasm | 84.0 | 98.6 | 96.7 | 1.17x | 1.15x |
| tsv+locations | 108.6 | 105.2 | 83.0 | 0.97x | 0.76x |
| tsv-wasm+locations | 70.6 | 80.1 | 72.0 | 1.13x | 1.02x |
| tsv-internal | 263.2 | — | — | — | — |
| tsv-wasm-internal | 127.4 | 155.4 | 168.1 | 1.22x | 1.32x |
| postcss | 46.0 | 45.1 | 36.9 | 0.98x | 0.80x |

## format/css

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 1.0 | 1.0 | 1.2 | 0.98x | 1.19x |
| tsv | 138.1 | 137.4 | 142.8 | 0.99x | 1.03x |
| tsv-wasm | 66.9 | 82.9 | 86.0 | 1.24x | 1.29x |
| oxfmt | 32.0 | 31.4 | 32.1 | 0.98x | 1.00x |
| biome-wasm | 6.4 | 7.2 | 7.3 | 1.13x | 1.15x |
| malva-wasm | 24.8 | 29.0 | 28.5 | 1.17x | 1.15x |
