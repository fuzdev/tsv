# tsv benchmark results — cross-runtime

**Generated:** 2026-12-05T03:26:34.084Z

**Runtimes:** deno, node, bun — each runtime’s full report is its `report.<runtime>.{json,md}` sibling.

- `deno` 2.9.8: 44fc1b57 @ 2026-12-05T00:43:42.315Z (tsv 0.9.0) — corpora e6e8f9111
- `node` 26.13.0: 44fc1b57 @ 2026-12-05T01:38:49.368Z (tsv 0.9.0) — corpora e6e8f9111
- `bun` 1.4.5: 44fc1b57 @ 2026-12-05T02:33:56.756Z (tsv 0.9.0) — corpora e6e8f9111
- `conformance` (node, coverage-only): 44fc1b57 @ 2026-12-05T03:25:31.940Z (tsv 0.9.0)

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64

**Native build:** every native tsv row (FFI under Deno, N-API under Node/Bun) measures a profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which any sibling’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The FFI library's profile is its own: the library itself, in process under Deno through the bench’s own FFI wrapper — every export on every file: the JSON parse, the tape route (the tape export and its decode), parse_internal and format. The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Not measured everywhere:** bun — oxc-parser-raw. The implementation behind each row failed to load on the runtime(s) named, so it contributes no measurement there — a row thinner than its neighbours, or missing outright, is a load failure rather than a speed result. The per-runtime report’s `unavailable` carries the impl and the cause.

**Unstable:** 4 per-runtime measurement(s) were not stable, so every ratio through them is unreadable — `parse/typescript/oxc-parser-wasm` bun (cv 3.3%, raw 3.3%, drift +6.7%, pass spread 2.1%, n=24); `parse/typescript/oxc-parser-raw` node (cv 5.3%, raw 4.8%, drift +3.2%, pass spread 10.4%, n=29); `parse/typescript/yuku-parser-wasm` deno (cv 4.4%, raw 5.1%, drift -5.4%, pass spread 3.6%, n=22); `format/css/biome-wasm` bun (cv 4.2%, raw 4.2%, drift -5.7%, pass spread 1.1%, n=102). The cell is marked `⚠` in its table. A drift is a cost that moved WHILE the row was measured (the median of the second half of its timings against the first’s — negative: it got faster, still warming up; positive: it got slower, degrading); the cleaned cv cannot see it, and a longer window moves such a row’s answer rather than converging it. A pass spread is how far apart the row’s passes sat — each a fresh process — so a wide one is a level that depends on the process the row was drawn in. Re-run the runtime before reading the row, and read the per-runtime report’s §Unstable Rows for the row’s own detail.

**Within noise:** 8 per-runtime delta(s) are smaller than the two measurements' combined variation, so they are not runtime effects — `parse/svelte/tsv-wasm-internal` node/bun (0.2% vs 1.4% noise, n=3/3); `format/svelte/tsv` node/bun (0.0% vs 0.5% noise, n=3/3); `parse/typescript/tsv-wasm+locations` deno/bun (0.2% vs 0.8% noise, n=3/3); `parse/typescript/oxc-parser` deno/node (0.1% vs 0.6% noise, n=3/3); `format/typescript/tsv` node/bun (0.2% vs 0.5% noise, n=3/3); `format/typescript/oxfmt` deno/node (0.8% vs 1.7% noise, n=3/3); `parse/css/svelte/compiler` deno/node (0.9% vs 1.2% noise, n=3/3); `format/css/oxfmt` deno/bun (0.2% vs 1.1% noise, n=3/3). Read those cells as "no difference". The noise behind each side is the spread of its row's pass means (`entries[].pass_mean_ns` in the per-runtime JSON) where the row was timed in several fresh processes, and its sweep-level `cv` only where it was not — NOT that report's §Unstable Rows, which lists only rows past its own thresholds and so names none of these: a cell lands here whenever the delta is small relative to the noise. `n` counts what each side was read from — passes, or cleaned sweeps for a one-pass sibling — and a side under 3 passes or 10 sweeps is left unclassified rather than called quiet on an estimate that thin. Every pair of runtimes is classified, not only each against the ratio base, and a row named under **Unstable** above is never classified here.

A per-runtime delta on the same row is the signal: same engine, different runtime + binding boundary (Deno → FFI, Node/Bun → N-API). Ratios are vs `deno` (> 1 = faster than deno). A group (or row) flagged `⚠ files …` iterated *different per-runtime intersections* (each runtime times the files all its impls passed preflight on), so a sliver of the ratio can be file-set difference rather than runtime effect.

## parse/svelte

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| svelte/compiler | 1.4 | 1.3 | 1.2 | 0.90x | 0.85x |
| tsv | 16.5 | 15.9 | 14.2 | 0.96x | 0.86x |
| tsv-wasm | 9.0 | 10.3 | 9.1 | 1.14x | 1.01x |
| tsv+locations | 12.0 | 11.6 | 9.2 | 0.97x | 0.77x |
| tsv-wasm+locations | 7.3 | 8.1 | 6.7 | 1.11x | 0.92x |
| tsv-internal | 43.2 | — | — | — | — |
| tsv-wasm-internal | 20.2 | 24.0 | 24.1 | 1.19x | 1.19x |
| rsvelte-parse | 1.0 | 0.9 | 1.3 | 0.98x | 1.30x |
| rsvelte-parse-skip-expr-loc | 1.6 | 1.6 | 2.0 | 0.99x | 1.24x |

## format/svelte

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 0.1 | 0.1 | 0.1 | 0.95x | 1.15x |
| tsv | 11.5 | 11.8 | 11.8 | 1.02x | 1.02x |
| tsv-wasm | 4.8 | 5.5 | 5.4 | 1.16x | 1.14x |
| oxfmt | 0.1 | 0.1 | 0.1 | 0.97x | 1.17x |
| biome-wasm | 0.6 | 0.7 | 0.6 | 1.10x | 1.02x |

## parse/typescript

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| acorn-typescript | 0.6 | 0.5 | 0.5 | 0.79x | 0.88x |
| tsv | 3.6 | 3.4 | 3.2 | 0.96x | 0.90x |
| tsv-wasm | 2.0 | 2.3 | 2.2 | 1.16x | 1.10x |
| tsv+locations | 2.6 | 2.5 | 2.2 | 0.96x | 0.84x |
| tsv-wasm+locations | 1.7 | 1.8 | 1.7 | 1.11x | 1.00x |
| tsv-internal | 8.4 | — | — | — | — |
| tsv-wasm-internal | 3.9 | 4.7 | 4.9 | 1.19x | 1.23x |
| oxc-parser | 0.5 | 0.5 | 0.9 | 1.00x | 1.81x |
| oxc-parser-wasm | 0.5 | 0.5 | 0.7 ⚠ | 1.03x | 1.44x ⚠ |
| oxc-parser-raw | 2.1 | 2.2 ⚠ | — | 1.04x ⚠ | — |
| yuku-parser | 1.4 | 1.8 | 2.1 | 1.23x | 1.44x |
| yuku-parser-wasm | 1.7 ⚠ | 2.4 | 2.8 | 1.36x ⚠ | 1.60x ⚠ |
| swc | 0.4 | 0.4 | 0.7 | 0.97x | 1.53x |

## format/typescript

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 0.0 | 0.0 | 0.0 | 0.92x | 0.96x |
| tsv | 2.1 | 2.1 | 2.1 | 0.99x | 0.99x |
| tsv-wasm | 0.9 | 1.1 | 1.1 | 1.18x | 1.16x |
| oxfmt | 0.9 | 0.9 | 0.9 | 1.01x | 1.03x |
| biome-wasm | 0.2 | 0.2 | 0.2 | 1.13x | 1.11x |
| dprint-wasm | 0.5 | 0.6 | 0.7 | 1.18x | 1.23x |

## parse/css

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| svelte/compiler | 51.2 | 51.6 | 26.9 | 1.01x | 0.53x |
| tsv | 136.6 | 129.9 | 116.1 | 0.95x | 0.85x |
| tsv-wasm | 75.5 | 90.9 | 89.3 | 1.20x | 1.18x |
| tsv+locations | 102.5 | 99.0 | 79.0 | 0.97x | 0.77x |
| tsv-wasm+locations | 64.6 | 74.3 | 68.2 | 1.15x | 1.06x |
| tsv-internal | 259.6 | — | — | — | — |
| tsv-wasm-internal | 125.1 | 153.1 | 165.1 | 1.22x | 1.32x |
| postcss | 46.1 | 45.2 | 36.8 | 0.98x | 0.80x |

## format/css

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 1.0 | 0.9 | 1.2 | 0.94x | 1.18x |
| tsv | 136.8 | 135.5 | 140.2 | 0.99x | 1.02x |
| tsv-wasm | 66.3 | 80.8 | 85.8 | 1.22x | 1.30x |
| oxfmt | 31.6 | 30.9 | 31.6 | 0.98x | 1.00x |
| biome-wasm | 6.3 | 7.2 | 7.3 ⚠ | 1.13x | 1.15x ⚠ |
| malva-wasm | 12.4 | 14.1 | 12.2 | 1.14x | 0.98x |
