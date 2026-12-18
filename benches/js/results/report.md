# tsv benchmark results — cross-runtime

**Generated:** 2026-12-18T01:58:38.593Z

**Runtimes:** deno, node, bun — each runtime’s full report is its `report.<runtime>.{json,md}` sibling.

- `deno` 2.9.9: b67d8d4e @ 2026-12-17T23:13:53.676Z (tsv 0.13.0) — corpora f4f0cf7cb
- `node` 26.15.1: b67d8d4e @ 2026-12-18T00:09:25.068Z (tsv 0.13.0) — corpora f4f0cf7cb
- `bun` 1.4.5: b67d8d4e @ 2026-12-18T01:07:22.778Z (tsv 0.13.0) — corpora f4f0cf7cb
- `conformance` (node, coverage-only): b67d8d4e @ 2026-12-18T01:57:34.532Z (tsv 0.13.0)

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64

**Native build:** every native tsv row (FFI under Deno, N-API under Node/Bun) measures a profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which any sibling’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The FFI library's profile is its own: the library itself, in process under Deno through the bench’s own FFI wrapper — every export on every file: the JSON parse, the tape route (the tape export and its decode), parse_internal and format. The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Unstable:** 3 per-runtime measurement(s) were not stable, so every ratio through them is unreadable — `parse/svelte/svelte/compiler` node (cv 6.3%, raw 7.6%, drift +7.3%, pass spread 7.0%, n=20); `parse/typescript/swc` deno (cv 3.0%, raw 3.0%, drift +0.2%, pass spread 6.7%, n=24); `format/typescript/dprint-wasm` node (cv 2.8%, raw 2.8%, drift -0.2%, pass spread 6.1%, n=24). The cell is marked `⚠` in its table. A drift is a cost that moved WHILE the row was measured (the median of the second half of its timings against the first’s — negative: it got faster, still warming up; positive: it got slower, degrading); the cleaned cv cannot see it, and a longer window moves such a row’s answer rather than converging it. A pass spread is how far apart the row’s passes sat — each a fresh process — so a wide one is a level that depends on the process the row was drawn in. Re-run the runtime before reading the row, and read the per-runtime report’s §Unstable Rows for the row’s own detail.

**Within noise:** 8 per-runtime delta(s) are smaller than the two measurements' combined variation, so they are not runtime effects — `format/svelte/tsv` node/bun (0.1% vs 0.6% noise, n=3/3); `parse/typescript/oxc-parser-wasm` deno/node (0.6% vs 0.7% noise, n=3/3); `format/typescript/tsv` deno/node (0.1% vs 0.7% noise, n=3/3); `format/typescript/tsv` deno/bun (0.1% vs 0.6% noise, n=3/3); `format/typescript/tsv` node/bun (0.2% vs 0.5% noise, n=3/3); `format/typescript/oxfmt` deno/node (0.2% vs 1.3% noise, n=3/3); `parse/css/tsv` deno/node (0.1% vs 0.5% noise, n=3/3); `format/css/oxfmt` deno/node (0.4% vs 2.0% noise, n=3/3). Read those cells as "no difference". The noise behind each side is the spread of its row's pass means (`entries[].pass_mean_ns` in the per-runtime JSON) where the row was timed in several fresh processes, and its sweep-level `cv` only where it was not — NOT that report's §Unstable Rows, which lists only rows past its own thresholds and so names none of these: a cell lands here whenever the delta is small relative to the noise. `n` counts what each side was read from — passes, or cleaned sweeps for a one-pass sibling — and a side under 3 passes or 10 sweeps is left unclassified rather than called quiet on an estimate that thin. Every pair of runtimes is classified, not only each against the ratio base, and a row named under **Unstable** above is never classified here.

A per-runtime delta on the same row is the signal: same engine, different runtime + binding boundary (Deno → FFI, Node/Bun → N-API). Ratios are vs `deno` (> 1 = faster than deno). A group (or row) flagged `⚠ files …` iterated *different per-runtime intersections* (each runtime times the files all its impls passed preflight on), so a sliver of the ratio can be file-set difference rather than runtime effect.

## parse/svelte

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| svelte/compiler | 1.6 | 1.2 ⚠ | 1.2 | 0.74x ⚠ | 0.79x |
| tsv | 17.5 | 18.3 | 15.9 | 1.04x | 0.91x |
| tsv-wasm | 9.9 | 11.2 | 10.0 | 1.13x | 1.01x |
| tsv+locations | 12.6 | 13.0 | 10.1 | 1.03x | 0.80x |
| tsv-wasm+locations | 7.9 | 8.7 | 7.3 | 1.10x | 0.92x |
| tsv-internal | 44.1 | — | — | — | — |
| tsv-wasm-internal | 20.5 | 24.4 | 25.0 | 1.19x | 1.22x |
| rsvelte-parse | 1.0 | 0.9 | 1.3 | 0.97x | 1.30x |
| rsvelte-parse-skip-expr-loc | 1.7 | 1.6 | 2.0 | 0.97x | 1.23x |

## format/svelte

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 0.1 | 0.1 | 0.1 | 0.88x | 1.22x |
| tsv | 12.9 | 13.4 | 13.4 | 1.03x | 1.03x |
| tsv-wasm | 5.1 | 6.0 | 5.9 | 1.19x | 1.17x |
| oxfmt | 0.1 | 0.1 | 0.1 | 0.88x | 1.21x |
| biome-wasm | 0.6 | 0.7 | 0.6 | 1.11x | 1.03x |

## parse/typescript

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| acorn-typescript | 0.6 | 0.5 | 0.5 | 0.74x | 0.83x |
| tsv | 3.9 | 3.9 | 3.6 | 1.01x | 0.93x |
| tsv-wasm | 2.2 | 2.5 | 2.4 | 1.18x | 1.12x |
| tsv+locations | 2.8 | 2.7 | 2.4 | 0.98x | 0.86x |
| tsv-wasm+locations | 1.8 | 2.0 | 1.8 | 1.10x | 0.98x |
| tsv-internal | 8.8 | — | — | — | — |
| tsv-wasm-internal | 4.1 | 4.9 | 5.1 | 1.20x | 1.25x |
| oxc-parser | 0.5 | 0.5 | 1.0 | 0.97x | 1.84x |
| oxc-parser-wasm | 0.5 | 0.5 | 0.7 | 1.01x | 1.38x |
| oxc-parser-raw | 4.0 | 4.3 | 3.9 | 1.08x | 0.97x |
| yuku | 3.9 | 3.8 | 3.3 | 0.97x | 0.84x |
| yuku-wasm | 1.8 | 3.2 | 2.9 | 1.76x | 1.58x |
| swc | 0.4 ⚠ | 0.4 | 0.6 | 0.99x ⚠ | 1.59x ⚠ |

## format/typescript

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 0.0 | 0.0 | 0.0 | 0.85x | 1.04x |
| tsv | 2.4 | 2.4 | 2.4 | 1.00x | 1.00x |
| tsv-wasm | 1.0 | 1.2 | 1.2 | 1.22x | 1.19x |
| oxfmt | 0.9 | 0.9 | 0.9 | 1.00x | 1.02x |
| biome-wasm | 0.2 | 0.2 | 0.2 | 1.14x | 1.13x |
| dprint-wasm | 0.5 | 0.6 ⚠ | 0.7 | 1.18x ⚠ | 1.24x |

## parse/css

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| svelte/compiler | 50.3 | 52.8 | 27.2 | 1.05x | 0.54x |
| tsv | 144.0 | 144.1 | 132.4 | 1.00x | 0.92x |
| tsv-wasm | 83.3 | 98.9 | 96.0 | 1.19x | 1.15x |
| tsv+locations | 107.5 | 107.1 | 86.9 | 1.00x | 0.81x |
| tsv-wasm+locations | 70.2 | 80.2 | 72.5 | 1.14x | 1.03x |
| tsv-internal | 257.4 | — | — | — | — |
| tsv-wasm-internal | 127.3 | 156.4 | 169.4 | 1.23x | 1.33x |
| postcss | 47.1 | 45.3 | 37.0 | 0.96x | 0.79x |

## format/css

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 1.0 | 0.9 | 1.2 | 0.90x | 1.20x |
| tsv | 137.9 | 136.8 | 141.6 | 0.99x | 1.03x |
| tsv-wasm | 66.7 | 82.2 | 86.3 | 1.23x | 1.29x |
| oxfmt | 38.2 | 38.0 | 39.7 | 1.00x | 1.04x |
| biome-wasm | 6.3 | 7.2 | 7.4 | 1.14x | 1.16x |
| malva-wasm | 24.6 | 29.0 | 28.7 | 1.18x | 1.17x |
