# tsv benchmark results — cross-runtime

**Generated:** 2026-11-29T06:55:31.763Z

**Runtimes:** deno, node, bun — each runtime’s full report is its `report.<runtime>.{json,md}` sibling.

- `deno` 2.9.8: 3d0f2beb @ 2026-11-29T04:00:28.744Z (tsv 0.8.1) — corpora ee37bdf96
- `node` 26.13.0: 3d0f2beb @ 2026-11-29T04:59:17.377Z (tsv 0.8.1) — corpora ee37bdf96
- `bun` 1.4.4: 3d0f2beb @ 2026-11-29T05:59:42.973Z (tsv 0.8.1) — corpora ee37bdf96
- `conformance` (node, coverage-only): 3d0f2beb @ 2026-11-29T06:54:34.518Z (tsv 0.8.1)

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64

**Native build:** every native tsv row (FFI under Deno, N-API under Node/Bun) measures a profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which any sibling’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The FFI library's profile is its own: the library itself, in process under Deno through the bench’s own FFI wrapper — every export on every file: the JSON parse, the tape route (the tape export and its decode), parse_internal and format. The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Not measured everywhere:** bun — oxc-parser-raw. The implementation behind each row failed to load on the runtime(s) named, so it contributes no measurement there — a row thinner than its neighbours, or missing outright, is a load failure rather than a speed result. The per-runtime report’s `unavailable` carries the impl and the cause.

**Unstable:** 3 per-runtime measurement(s) were not stable, so every ratio through them is unreadable — `parse/typescript/oxc-parser-wasm` bun (cv 3.6%, raw 3.6%, drift +6.2%, pass spread 1.1%, n=24); `parse/typescript/oxc-parser-raw` node (cv 5.0%, raw 4.8%, drift +2.4%, pass spread 12.0%, n=29); `parse/typescript/yuku-parser-wasm` deno (cv 5.2%, raw 5.3%, drift +0.8%, pass spread 6.7%, n=24). The cell is marked `⚠` in its table. A drift is a cost that moved WHILE the row was measured (the median of the second half of its timings against the first’s — negative: it got faster, still warming up; positive: it got slower, degrading); the cleaned cv cannot see it, and a longer window moves such a row’s answer rather than converging it. A pass spread is how far apart the row’s passes sat — each a fresh process — so a wide one is a level that depends on the process the row was drawn in. Re-run the runtime before reading the row, and read the per-runtime report’s §Unstable Rows for the row’s own detail.

**Within noise:** 12 per-runtime delta(s) are smaller than the two measurements' combined variation, so they are not runtime effects — `format/svelte/tsv` node/bun (0.4% vs 0.6% noise, n=3/3); `format/typescript/tsv` deno/bun (0.5% vs 0.6% noise, n=3/3); `format/typescript/tsv` node/bun (0.0% vs 0.5% noise, n=3/3); `format/typescript/tsv-wasm` node/bun (0.7% vs 0.9% noise, n=3/3); `format/typescript/oxfmt` deno/node (0.6% vs 2.0% noise, n=3/3); `format/typescript/oxfmt` deno/bun (1.8% vs 2.0% noise, n=3/3); `format/typescript/biome-wasm` node/bun (1.2% vs 1.2% noise, n=3/3); `format/typescript/dprint-wasm` node/bun (0.2% vs 0.6% noise, n=3/3); `parse/css/tsv-wasm` node/bun (0.8% vs 0.9% noise, n=3/3); `format/css/oxfmt` deno/node (0.1% vs 2.4% noise, n=3/3); `format/css/oxfmt` deno/bun (1.1% vs 2.2% noise, n=3/3); `format/css/oxfmt` node/bun (1.2% vs 1.7% noise, n=3/3). Read those cells as "no difference". The noise behind each side is the spread of its row's pass means (`entries[].pass_mean_ns` in the per-runtime JSON) where the row was timed in several fresh processes, and its sweep-level `cv` only where it was not — NOT that report's §Unstable Rows, which lists only rows past its own thresholds and so names none of these: a cell lands here whenever the delta is small relative to the noise. `n` counts what each side was read from — passes, or cleaned sweeps for a one-pass sibling — and a side under 3 passes or 10 sweeps is left unclassified rather than called quiet on an estimate that thin. Every pair of runtimes is classified, not only each against the ratio base, and a row named under **Unstable** above is never classified here.

A per-runtime delta on the same row is the signal: same engine, different runtime + binding boundary (Deno → FFI, Node/Bun → N-API). Ratios are vs `deno` (> 1 = faster than deno). A group (or row) flagged `⚠ files …` iterated *different per-runtime intersections* (each runtime times the files all its impls passed preflight on), so a sliver of the ratio can be file-set difference rather than runtime effect.

## parse/svelte

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| svelte/compiler | 1.4 | 1.3 | 1.2 | 0.89x | 0.84x |
| tsv | 16.4 | 15.7 | 14.1 | 0.96x | 0.86x |
| tsv-wasm | 8.8 | 10.1 | 9.0 | 1.14x | 1.02x |
| tsv+locations | 11.8 | 11.5 | 9.1 | 0.97x | 0.77x |
| tsv-wasm+locations | 7.2 | 8.0 | 6.6 | 1.11x | 0.92x |
| tsv-internal | 42.8 | 46.2 | 47.3 | 1.08x | 1.11x |
| tsv-wasm-internal | 19.7 | 23.3 | 23.9 | 1.18x | 1.21x |
| rsvelte-parse | 0.9 | 0.9 | 1.2 | 0.98x | 1.30x |
| rsvelte-parse-skip-expr-loc | 1.6 | 1.6 | 2.0 | 0.98x | 1.23x |

## format/svelte

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 0.1 | 0.1 | 0.1 | 0.95x | 1.14x |
| tsv | 11.4 | 11.9 | 12.0 | 1.05x | 1.05x |
| tsv-wasm | 4.7 | 5.5 | 5.4 | 1.17x | 1.15x |
| oxfmt | 0.1 | 0.1 | 0.1 | 0.97x | 1.19x |
| biome-wasm | 0.5 | 0.5 | 0.5 | 1.10x | 1.04x |

## parse/typescript

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| acorn-typescript | 0.6 | 0.5 | 0.5 | 0.80x | 0.88x |
| tsv | 3.6 | 3.4 | 3.2 | 0.96x | 0.90x |
| tsv-wasm | 2.0 | 2.3 | 2.2 | 1.16x | 1.11x |
| tsv+locations | 2.6 | 2.5 | 2.2 | 0.97x | 0.85x |
| tsv-wasm+locations | 1.6 | 1.8 | 1.7 | 1.12x | 1.01x |
| tsv-internal | 8.3 | 8.4 | 9.0 | 1.01x | 1.09x |
| tsv-wasm-internal | 3.9 | 4.6 | 4.8 | 1.18x | 1.24x |
| oxc-parser | 0.5 | 0.5 | 1.0 | 0.99x | 1.91x |
| oxc-parser-wasm | 0.5 | 0.5 | 0.7 ⚠ | 1.03x | 1.45x ⚠ |
| oxc-parser-raw | 1.9 | 1.9 ⚠ | — | 1.02x ⚠ | — |
| yuku-parser | 1.5 | 1.8 | 2.1 | 1.23x | 1.43x |
| yuku-parser-wasm | 1.7 ⚠ | 2.4 | 2.8 | 1.38x ⚠ | 1.62x ⚠ |
| swc | 0.4 | 0.4 | 0.6 | 0.97x | 1.52x |

## format/typescript

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 0.0 | 0.0 | 0.0 | 0.89x | 0.97x |
| tsv | 2.1 | 2.1 | 2.1 | 1.00x | 1.00x |
| tsv-wasm | 0.9 | 1.1 | 1.1 | 1.18x | 1.17x |
| oxfmt | 0.9 | 0.9 | 0.9 | 0.99x | 1.02x |
| biome-wasm | 0.1 | 0.1 | 0.1 | 1.12x | 1.11x |
| dprint-wasm | 0.2 | 0.2 | 0.2 | 1.16x | 1.17x |

## parse/css

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| svelte/compiler | 50.9 | 52.6 | 27.1 | 1.03x | 0.53x |
| tsv | 134.1 | 128.6 | 117.0 | 0.96x | 0.87x |
| tsv-wasm | 74.4 | 88.3 | 89.0 | 1.19x | 1.20x |
| tsv+locations | 101.9 | 98.3 | 78.6 | 0.97x | 0.77x |
| tsv-wasm+locations | 63.0 | 72.5 | 67.6 | 1.15x | 1.07x |
| tsv-internal | 251.2 | 255.8 | 276.5 | 1.02x | 1.10x |
| tsv-wasm-internal | 120.0 | 147.5 | 164.7 | 1.23x | 1.37x |
| postcss | 45.9 | 44.8 | 35.2 | 0.98x | 0.77x |

## format/css

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 1.0 | 1.0 | 1.2 | 0.96x | 1.17x |
| tsv | 133.9 | 136.3 | 141.8 | 1.02x | 1.06x |
| tsv-wasm | 65.3 | 80.0 | 85.8 | 1.22x | 1.31x |
| oxfmt | 29.0 | 29.0 | 29.4 | 1.00x | 1.01x |
| biome-wasm | 5.7 | 6.5 | 6.6 | 1.14x | 1.16x |
| malva-wasm | 12.5 | 14.1 | 12.1 | 1.13x | 0.97x |
