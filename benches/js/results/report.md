# tsv benchmark results — cross-runtime

**Generated:** 2026-12-05T19:27:06.788Z

**Runtimes:** deno, node, bun — each runtime’s full report is its `report.<runtime>.{json,md}` sibling.

- `deno` 2.9.8: f08be8a8 @ 2026-12-05T16:44:48.610Z (tsv 0.9.0) — corpora e6e8f9111
- `node` 26.13.0: f08be8a8 @ 2026-12-05T17:39:59.420Z (tsv 0.9.0) — corpora e6e8f9111
- `bun` 1.4.5: f08be8a8 @ 2026-12-05T18:34:55.307Z (tsv 0.9.0) — corpora e6e8f9111
- `conformance` (node, coverage-only): f08be8a8 @ 2026-12-05T19:26:04.005Z (tsv 0.9.0)

**Machine:** AMD Ryzen 5 PRO 7530U with Radeon Graphics · linux/x86_64

**Native build:** every native tsv row (FFI under Deno, N-API under Node/Bun) measures a profile-guided build, trained on the corpus snapshot's `origin: own` collections — none of which any sibling’s corpus holds (zzz, fuz_app, fuz_blog, fuz_code, fuz_css, docs.fuz.dev, fuz_repos, fuz_template, fuz_ui, fuz_util, mdz, gro, svelte-docinfo, tsv.fuz.dev, ryanatkn.com, earbetter, cosmicplayground). The FFI library's profile is its own: the library itself, in process under Deno through the bench’s own FFI wrapper — every export on every file: the JSON parse, the tape route (the tape export and its decode), parse_internal and format. The N-API addon's is the shipped addon's: the addon itself — parse on every file and format --jobs 1 over the tree through the @fuzdev/tsv loader’s cli.js, the type strip, the import records and the tape route (parse_<lang> from @fuzdev/tsv/parse) in process — the training the published addon gets. WASM rows are not profile-guided.

**Not measured everywhere:** bun — oxc-parser-raw. The implementation behind each row failed to load on the runtime(s) named, so it contributes no measurement there — a row thinner than its neighbours, or missing outright, is a load failure rather than a speed result. The per-runtime report’s `unavailable` carries the impl and the cause.

**Unstable:** 4 per-runtime measurement(s) were not stable, so every ratio through them is unreadable — `parse/svelte/tsv+locations` node (cv 2.8%, raw 2.8%, drift -0.2%, pass spread 6.4%, n=168); `parse/typescript/oxc-parser-wasm` bun (cv 2.6%, raw 2.6%, drift +5.5%, pass spread 1.8%, n=24); `parse/typescript/oxc-parser-raw` node (cv 4.9%, raw 4.7%, drift -2.0%, pass spread 11.0%, n=31); `format/css/prettier` deno (cv 2.8%, raw 2.8%, drift -5.1%, pass spread 4.9%, n=24). The cell is marked `⚠` in its table. A drift is a cost that moved WHILE the row was measured (the median of the second half of its timings against the first’s — negative: it got faster, still warming up; positive: it got slower, degrading); the cleaned cv cannot see it, and a longer window moves such a row’s answer rather than converging it. A pass spread is how far apart the row’s passes sat — each a fresh process — so a wide one is a level that depends on the process the row was drawn in. Re-run the runtime before reading the row, and read the per-runtime report’s §Unstable Rows for the row’s own detail.

**Within noise:** 11 per-runtime delta(s) are smaller than the two measurements' combined variation, so they are not runtime effects — `parse/svelte/tsv-wasm` deno/bun (0.0% vs 1.3% noise, n=3/3); `parse/svelte/tsv-wasm-internal` node/bun (0.0% vs 1.5% noise, n=3/3); `format/svelte/tsv` node/bun (0.2% vs 0.7% noise, n=3/3); `parse/typescript/oxc-parser` deno/node (0.5% vs 1.3% noise, n=3/3); `format/typescript/prettier` deno/bun (0.2% vs 1.9% noise, n=3/3); `format/typescript/tsv` deno/node (0.0% vs 1.0% noise, n=3/3); `format/typescript/tsv` deno/bun (0.0% vs 0.7% noise, n=3/3); `format/typescript/tsv` node/bun (0.0% vs 0.8% noise, n=3/3); `format/typescript/oxfmt` deno/node (0.9% vs 1.6% noise, n=3/3); `parse/css/postcss` deno/node (0.3% vs 2.1% noise, n=3/3); `format/css/oxfmt` deno/bun (1.4% vs 1.7% noise, n=3/3). Read those cells as "no difference". The noise behind each side is the spread of its row's pass means (`entries[].pass_mean_ns` in the per-runtime JSON) where the row was timed in several fresh processes, and its sweep-level `cv` only where it was not — NOT that report's §Unstable Rows, which lists only rows past its own thresholds and so names none of these: a cell lands here whenever the delta is small relative to the noise. `n` counts what each side was read from — passes, or cleaned sweeps for a one-pass sibling — and a side under 3 passes or 10 sweeps is left unclassified rather than called quiet on an estimate that thin. Every pair of runtimes is classified, not only each against the ratio base, and a row named under **Unstable** above is never classified here.

A per-runtime delta on the same row is the signal: same engine, different runtime + binding boundary (Deno → FFI, Node/Bun → N-API). Ratios are vs `deno` (> 1 = faster than deno). A group (or row) flagged `⚠ files …` iterated *different per-runtime intersections* (each runtime times the files all its impls passed preflight on), so a sliver of the ratio can be file-set difference rather than runtime effect.

## parse/svelte

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| svelte/compiler | 1.4 | 1.3 | 1.2 | 0.90x | 0.85x |
| tsv | 16.6 | 15.9 | 14.1 | 0.96x | 0.85x |
| tsv-wasm | 9.0 | 10.3 | 9.0 | 1.14x | 1.00x |
| tsv+locations | 12.0 | 11.3 ⚠ | 9.1 | 0.94x ⚠ | 0.76x |
| tsv-wasm+locations | 7.4 | 8.2 | 6.7 | 1.11x | 0.91x |
| tsv-internal | 43.6 | — | — | — | — |
| tsv-wasm-internal | 20.2 | 24.1 | 24.1 | 1.20x | 1.19x |
| rsvelte-parse | 1.0 | 1.0 | 1.3 | 0.99x | 1.30x |
| rsvelte-parse-skip-expr-loc | 1.6 | 1.6 | 2.0 | 0.98x | 1.24x |

## format/svelte

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 0.1 | 0.1 | 0.1 | 0.96x | 1.16x |
| tsv | 11.6 | 11.9 | 11.9 | 1.03x | 1.03x |
| tsv-wasm | 4.7 | 5.5 | 5.5 | 1.17x | 1.16x |
| oxfmt | 0.1 | 0.1 | 0.1 | 0.98x | 1.17x |
| biome-wasm | 0.6 | 0.7 | 0.6 | 1.09x | 1.02x |

## parse/typescript

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| acorn-typescript | 0.6 | 0.5 | 0.5 | 0.77x | 0.88x |
| tsv | 3.6 | 3.4 | 3.2 | 0.96x | 0.88x |
| tsv-wasm | 2.0 | 2.3 | 2.2 | 1.16x | 1.09x |
| tsv+locations | 2.6 | 2.5 | 2.2 | 0.96x | 0.83x |
| tsv-wasm+locations | 1.7 | 1.9 | 1.6 | 1.12x | 0.99x |
| tsv-internal | 8.5 | — | — | — | — |
| tsv-wasm-internal | 4.0 | 4.7 | 4.9 | 1.18x | 1.23x |
| oxc-parser | 0.5 | 0.5 | 0.9 | 0.99x | 1.84x |
| oxc-parser-wasm | 0.5 | 0.5 | 0.7 ⚠ | 1.04x | 1.44x ⚠ |
| oxc-parser-raw | 2.1 | 2.2 ⚠ | — | 1.03x ⚠ | — |
| yuku | 4.0 | 3.8 | 3.3 | 0.97x | 0.83x |
| yuku-wasm | 1.9 | 3.2 | 2.8 | 1.71x | 1.52x |
| swc | 0.4 | 0.4 | 0.7 | 0.98x | 1.54x |

## format/typescript

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 0.0 | 0.0 | 0.0 | 0.95x | 1.00x |
| tsv | 2.1 | 2.1 | 2.1 | 1.00x | 1.00x |
| tsv-wasm | 0.9 | 1.1 | 1.1 | 1.17x | 1.15x |
| oxfmt | 0.9 | 0.9 | 0.9 | 1.01x | 1.02x |
| biome-wasm | 0.2 | 0.2 | 0.2 | 1.13x | 1.12x |
| dprint-wasm | 0.5 | 0.6 | 0.7 | 1.18x | 1.22x |

## parse/css

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| svelte/compiler | 51.3 | 52.4 | 26.5 | 1.02x | 0.52x |
| tsv | 134.8 | 128.9 | 116.1 | 0.96x | 0.86x |
| tsv-wasm | 75.8 | 90.3 | 89.2 | 1.19x | 1.18x |
| tsv+locations | 103.3 | 99.3 | 78.1 | 0.96x | 0.76x |
| tsv-wasm+locations | 64.4 | 75.0 | 68.3 | 1.16x | 1.06x |
| tsv-internal | 258.5 | — | — | — | — |
| tsv-wasm-internal | 124.3 | 152.4 | 164.9 | 1.23x | 1.33x |
| postcss | 45.3 | 45.1 | 36.7 | 1.00x | 0.81x |

## format/css

| Impl | deno sweeps/sec | node sweeps/sec | bun sweeps/sec | node/deno | bun/deno |
| --- | ---: | ---: | ---: | ---: | ---: |
| prettier | 1.0 ⚠ | 1.0 | 1.2 | 0.96x ⚠ | 1.20x ⚠ |
| tsv | 135.9 | 135.3 | 139.9 | 1.00x | 1.03x |
| tsv-wasm | 66.5 | 80.9 | 86.1 | 1.22x | 1.30x |
| oxfmt | 31.3 | 31.0 | 31.8 | 0.99x | 1.01x |
| biome-wasm | 6.4 | 7.2 | 7.3 | 1.12x | 1.15x |
| malva-wasm | 12.4 | 14.1 | 12.2 | 1.14x | 0.98x |
