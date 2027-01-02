# Audit Gates

> The standing correctness audits over the formatter, the parsers and their wire contract, the Svelte compiler, and the canonical oracles all of them are graded against — what each proves, what it is blind to, how to run it, and where it gates. The [Overview](#overview) names each audit's task, and what `check` leaves out is [CLAUDE.md §Not in `check`](../CLAUDE.md#not-in-check); this doc is the full reference.

Most audits are pure Rust (no sidecar). Those gated in `npm run check` scan `tests/fixtures` — a curated, format-stable tree — so several are cheap tripwires there whose real yield is external corpora (`../prettier/tests/format`, the `../corpora` snapshot's collections, the `live` working trees): point them at real code after a printer change, or run `npm run audit:corpus`, the standing bundle for exactly that. Audits that need the feature-gated instrumentation (`_internal_swallow_check` / `_internal_comment_check`) build via the `_internal_audits` umbrella feature under `--profile corpus` — the single build world every `npm run check` audit shares (optimized + `panic = "unwind"`, so a formatter panic is caught and reported; plain `--release` is `panic = "abort"`, which kills the process). Every "build with `--profile corpus`" below means this. The umbrella also carries `_internal_store_check` ([architecture.md §Nested AST in Stores](./architecture.md#nested-ast-in-stores-inline-by-value-recursive-edges-by-id)), so every audit run also fails on a stale or foreign store handle and on a printer memo keyed by a copied node's address.

⚠️ A **stack overflow** is the one failure this containment cannot reach — not a panic, so no `catch_unwind` sees it and the sweep dies outright rather than reporting one file. So `tsv_debug`'s dispatch runs on the `tsv` binary's stated stack reservation (`tsv_cli::cli::stack`), which puts the depth an audit survives out of reach of ordinary input and, more to the point, makes it the same on every machine; see [cli.md §Recursion Depth](./cli.md#recursion-depth).

The Svelte compiler's *sidecar-dependent* harnesses — the corpus comparison, the validation-suite ratchet, the differential compile fuzzer — are not audits in this sense and are not gated here; they live in [compile_tooling.md](compile_tooling.md) and [compile_validation_ratchet.md](compile_validation_ratchet.md). The compile fixtures are the one split case: their parity legs are pure Rust and gate in `check`, their oracle-freshness leg needs the sidecar and gates in `conformance`, so both are documented [below](#compile-fixture-validation-compilefixturesvalidate).

**One seed resolution, one directory walk, and a vacuity floor that is not scope-dependent.** Every corpus-walking audit resolves its corpus through `resolve_seed_files` / `resolve_seed_files_named` (`tsv_debug`'s `cli/commands/profile.rs`): positional paths defaulting to `tests/fixtures`, one walk that prunes what `tsv format`'s own discovery prunes and keeps its extension set (`tsv_discover`'s safety nets, build-output heuristic, and `FORMATTABLE_EXTENSIONS` — so an audit's scope is the set the production formatter would process, not a hand-mirrored list), then the audit's own subject filter, so an empty scan says "no `.svelte` files found" rather than a flattened message. Ignore files are deliberately **not** consulted: the root `.formatignore` prunes the fixture trees (data, not format fixed points), so honoring it would resolve the audits' own default corpus to nothing.

- **An empty scan is an error at every scope, and so is a run that resolves files but grades none** (`check_graded_nonzero` — the corpus resolves fine and the parser rejects all of it). Each audit floors the count its own *verdict* rests on — files formatted, files compared, boundary sites probed, render keys checked: count every outcome that carries a verdict, exclude only those that could not be evaluated. A trivially-clean outcome is a verdict (a no-op format renders identically by identity) and counts; "the parser rejected it" does not.
- **The pinned minimums** (`FIXTURES_FORMATTED_MIN`, `comments:audit`'s `REGISTERED_MIN`) are the stronger *default-corpus* guard above that floor: they catch a corpus that shrank rather than vanished, and only a default run can be held to a number, so they stay `default_paths`-gated. They ask different questions — the file count catches a shrunken corpus or a diverged skip policy, the comment count catches *registration* collapsing while every file still formats — so `comments:audit` passes both.

## Overview

| audit | task | catches | gating |
| --- | --- | --- | --- |
| [Swallow](#line-comment-swallow-audit-swallowaudit) | `swallow:audit` | `//` line comment followed by content on one output line (silent content loss) | `npm run check`; `audit:corpus` (real code) |
| [Comment ledger](#comment-ledger-audit-commentsaudit) | `comments:audit` | a parsed comment DROPPED or DOUBLE-PRINTED (print-once) | `npm run check`; `audit:corpus` (real code) |
| [Gap injection](#gap-injection-audit-gapsaudit) | `gaps:audit` | comment drops — and `//` swallows — in gaps no fixture covers | `npm run check` (ratchet) |
| [Wire injection](#wire-injection-audit-wireaudit) | `wire:audit` | a WIRE divergence from the canonical parser that only a spelling no corpus contains reveals — the parse-side sibling of gap injection | on demand (`ws` green; `terminators` ⚠️ red by design) |
| [Blank injection](#blank-line-injection-audit-blanksaudit) | `blanks:audit` | blank-line handling: panic / idempotency / reparse (incl. node loss) / ledger / blank-run — plus the blank-DROP absorb pin (a new kind of silently-eaten blank) | `npm run check` (ratchet) |
| [Blank fabrication](#blank-fabrication-audit-fabricationaudit) | `fabrication:audit` | a blank line the formatter INVENTS on a pristine seed (the author never wrote it) | `npm run check` (ratchet); `audit:corpus` (real code) |
| [Comment census](#comment-census-audit-censusaudit) | `census:audit` | a comment interior lost, gained, or rewritten between raw input and raw output — parse-time drops included, which the ledger can't see | `npm run check` (ratchet); `audit:corpus` (real code) |
| [Print width](#print-width-audit-widthaudit) | `width:audit` | a new KIND of over-width output line — the shape a hard-limit bug takes | `npm run check` (ratchet) |
| [Ignore honoring](#ignore-directive-honoring-audit-ignoreaudit) | `ignore:audit` | `prettier-ignore` positions that silently reformat an ignored node, misbind a trailing directive, over-freeze, or lose the freeze on pass 2 | `npm run check` (ratchet) |
| [Build fanout](#build-fanout-audit-fanoutaudit) | `fanout:audit` | exponential doc-node rebuild in nested layout candidates; a node built many times, a doc that outgrows its source, or doc-walk / source-scan / printer-predicate work growing faster than quadratic in nesting or than linear in a sibling run — over the depth gate's whole sweep, the known-bug shapes and flat runs | `npm run check` (ratchet) |
| [Verbatim](#verbatim-audit-verbatimaudit) | `verbatim:audit` | a one-line statement or property the parser proved verbatim, and so printed from its source, where the printer would have written it otherwise | `npm run check` |
| [Raw-find scan](#raw-find-scan-audit-scanaudit) | `scan:audit` | new raw substring scans over source (comment-blind delimiter matching) | `npm run check` |
| [Self-format](#self-format-audit-formataudit) | `format:audit` | tsv failing to format its OWN TS/JS — a would-change file (non-idempotency) or a parse error (over-rejection) | `npm run check` |
| [Discovery parity](#corpus-discovery-parity-audit-discoveryaudit) | `discovery:audit` | `tsv format --list` over the `../corpora` snapshot naming a different file set than the snapshot's committed tree holds in tsv's extensions — a discovery prune firing on real code, or an extension drift | `npm run check` (when `../corpora` is present) |
| [Engine parity](#engine-parity-audit-enginesaudit) | `engines:audit` | the WASM engine and the native engine formatting — or type-stripping, collecting the import records of, or parsing — the same file to DIFFERENT bytes or trees (each engine's `./parse` `parse_<lang>` against the other's) — a wasm32-only divergence every other gate is blind to, since they all grade the native build | CI's `artifacts` job ONLY (needs both packages built; neither `npm run check` nor the publish path compares engines) |
| [Doc link](#doc-link-audit-docsaudit) | `docs:audit` | a doc-comment `[link]` that no longer resolves — a stale doc | `npm run check` |
| [docs.rs build](#docsrs-build-audit-docsauditdocsrs) | `docs:audit:docsrs` | a crate meant for docs.rs whose own doc build fails at its docs.rs feature set or at its defaults — a link to an item behind a feature that build leaves off, which the all-features workspace build resolves; a public item's doc linking a private item; a dead render — a link to a hidden item, which resolves but renders a dead `#anchor` or inert bracketed code | `npm run check` |
| [Published deps](#published-graph-dependency-audit-depsaudit) | `deps:audit` | a crate meant for publishing reaching `serde_json` through a normal or build dependency, at any feature set or target — the workspace entry's features would unify into a consumer's own `serde_json` and change how it deserializes | `npm run check` |
| [Package contents](#package-contents-audit-packageaudit) | `package:audit` | a crate meant for publishing whose crates.io tarball lacks its `README.md`, `LICENSE` (the root's bytes) or a required `NOTICE`, ships any other Markdown (`CLAUDE.md`), links relatively from its README, or states a `rust-version` other than the pinned toolchain's major.minor — plus cargo's publishable set drifting from the shared reader's, and a binary crate's binstall table naming an asset the release workflow does not upload (or missing a shipped target) | `npm run check` |
| [Crates publish rehearsal](#crates-publish-rehearsal-publishcrates) | `publish:crates` · `publish:crates:package` | a publishable crate that does not build ALONE from its tarball against its siblings' tarballs (what workspace feature unification hides); with the public-API gate, a crate whose public API breaks its published baseline at the level the version change states — a crate with no published baseline is SKIPPED loudly, never passed | CI's `artifacts` job (`publish:crates:package`, every commit); the release workflow's `crates` job (the full dry run: tag, dispatch, weekly) |
| [Wire-type drift](#wire-type-drift-check-checkast-types) | `check:ast-types` | the shipped `tsv_ast.d.ts`, generated from the AST schema table, not typing what the wire-JSON writers emit or the canonical parser's committed wire — plus a wire type the table has no entry for | `npm run check` |
| [Package declarations](#package-declaration-check-typecheckpackages) | `typecheck:packages` | a staged package's published `.d.ts` failing a consumer's strict compile — a lib the consumer did not ask for (TS2550), a name star-export ambiguation drops (TS2308), a type a package must not export, a README example that does not compile | `scripts/publish.ts` Step 6 (all four packages); on demand (needs `npm run bench:install`, so NOT in `npm run check`) |
| [ASCII scripts](#ascii-scripts-testnode-validateartifacts) | `test:node` (`scripts/ascii_sources_test.ts`) · `validate:artifacts` | a character outside ASCII in a script an npm package ships — one above U+00FF makes V8 hold the whole module two bytes per character on every cold load | `npm run check` (the sources, with no build); `validate:artifacts`: CI's `artifacts` job and `scripts/publish.ts` (the staged wasm packages, the glue included) |
| [Loc cross-grade](#loc-cross-grade-checkloc) | `check:loc` | tsv's loc wire and the shipped `locations.js` reconstruction of its span-only wire disagreeing on any fixture input — the two implementations of the one `loc` definition drifting apart | `npm run check` |
| [Tape gate](#tape-gate-checktape) | `check:tape` | the offline JS tape encoder and the Rust transcoder (the oracle) writing different bytes for one fixture wire, a wire writer's own tape (what the bindings ship) not printing back to its wire, or the shipped tape decoder — its fast path, or its iterative interpreter alone — reading back a tree that is not `JSON.parse`'s of the wire, key order included — or, in loc mode (`{locations: true}`), not that of the same parse's `loc`-bearing wire | `npm run check` |
| [Tape corpus](#tape-corpus-leg-tapecorpus) | `tape:corpus` | the same, over real code, and a stale decoder hot-shape list | `npm run conformance` (release) |
| [Pin agreement](#canonical-pin-agreement-audit-pinsaudit) | `pins:audit` | the three pin sites (the sidecar's manifest and lock, the bench's manifest) disagreeing on a canonical package's version — including the lockfile, which alone pins the oracle's own transitive deps | `npm run check` |
| [Checkout alignment](#checkout-alignment-audit-pinsauditcheckouts) | `pins:audit:checkouts` | a present `../svelte` / `../acorn-typescript` clone that is not the pinned version, or whose version file can't be read; checkout drift (warn — HEAD, or the `../corpora` snapshot's `collections/` tree id) | `npm run conformance` (preflight) |
| [Authoring independence](#authoring-independence-audit-authoringaudit) | `authoring:audit` | two render-equivalent authorings settling on two fixed points; non-idempotency | `npm run check`; `audit:corpus` (real code) |
| [Paren authoring](#paren-authoring-independence-audit-parenaudit) | `paren:audit` | a same-operator logical chain formatting differently from its redundantly-parenthesized twin — the class a rule left on the raw `binary.right` falls into, invisible on every paren-free authoring — and the relational `<`…`>` chain, whose pair is decided by a BYTE read a redundant shell can move | `npm run check` (with `--require-relational`); `audit:corpus` (real code, without it) |
| [Razor sweep](#print-width-razor-sweep-razoraudit) | `razor:audit` | width-keyed layout bugs — an F1 break at some column, and the stray line-head boundary space that is its OWN fixed point | `npm run check` |
| [Round-trip](#formatreparse-round-trip-audit-roundtripaudit) | `roundtrip:audit` · `roundtrip:audit:prettier` | formatted output the parser rejects (delimiter/structure corruption), or that DROPS / duplicates a node (the population census) | `npm run check` (fixtures always; the prettier suites when `../prettier` is present); `audit:corpus` (real code) |
| [Binding](#commenttoken-binding-audit-bindingaudit) | `binding:audit` | a glued comment re-bound to a different subtree by a migrating paren | `npm run check`; `audit:corpus` (real code) |
| [Render equivalence](#render-equivalence-audit-renderaudit) | `render:audit` | `tsv format` changing what a Svelte component renders | `npm run conformance` (release) |
| [Layout neutrality](#layout-neutrality-audit-neutrality_audit) | — | a layout gate reading comment *ownership* instead of page occupancy | dev tool (pre-ownership-change) |
| [Fuzz](#seeded-mutational-fuzzer-fuzzaudit) | `fuzz:audit` · `fuzz:audit:debug` | panic / non-idempotency / node loss / structural divergence on arbitrary input; a panic in the `locations` wire; a type-strip panic or contract break; an import-records panic or contract break; with `:debug`, a fired `debug_assert!` or overflow check | `npm run check`; `idempotency:sweep` / `audit:corpus` (real code); `fuzz:packages` (installed packages, mutated) |
| [F1 sweep](#f1-idempotency-sweep-idempotencysweep) | `idempotency:sweep` | pass-2 reflow on real code; a panic in the `locations` wire, a type-strip panic or contract break, an import-records panic or contract break | conformance cadence |
| [Corpus bundle](#the-corpus-bundle-auditcorpus) | `audit:corpus` | the content-loss / robustness bundle over real code | publish Step 3c |
| [Lexer diff](#differential-lexer-harness-lex_diff) | — | token-stream drift after a lexer change | dev tool |
| [Variant direction](#variant-whitespace-direction-audit-variantsaudit) | `variants:audit` | a `_compact` variant that ADDS whitespace, or a `_spaces` variant that REMOVES it — the pair's two directions collapsing into one | `npm run check` |
| [Schema](#schema-audit-schemaaudit) | `schema:audit` | an object tsv's wire emits that the AST schema table does not describe — an undeclared type, an extra or missing key, a key out of the table's order, a wrong value class — or a table entry, field or flag no fixture exercises, the table's child-bearing order against the canonical parser's, or a duplicate key in any object | `npm run check` |
| [AST schema table](./tasks.md#checkast-schema) | `check:ast-schema` | the AST schema table outside its vocabulary or canonical layout, or the committed `tsv_ast.d.ts` and tape code generated from it out of step with it | `npm run check` |
| [Audit code tests](./tasks.md#testaudits) | `test:audits` | a failing unit test behind a cargo feature — the injection audits' own, which `test` compiles out | `npm run check` |
| [Divergence coverage](./divergence_detector.md) | `divergence:audit` | a documented prettier divergence no detector pattern covers, or a pattern whose listing names a missing directory | on demand (⚠️ red by design) |
| [Conformance audit](#conformance-audit-conformanceaudit) | `conformance:audit` | doc/fixture catalog + link integrity | `npm run check` |
| [Compiler conformance](#compiler-conformance-audit-conformanceauditcompiler) | `conformance:audit:compiler` | compile-fixture divergence catalog + checklist ↔ `Refusal` drift | `npm run check` |
| [Canonicalizer](#canonicalizer-audit-canonicalizeaudit) | `canonicalize:audit` | canonical reprint non-idempotence / corrupt output / comment loss | `npm run check` |
| [Compile fixtures](#compile-fixture-validation-compilefixturesvalidate) | `compile:fixtures:validate` | a stale compile expectation (oracle freshness) · tsv-vs-expected compile parity · expected-file idempotence | parity legs in `npm run check` (`cargo test`); freshness in `npm run conformance` |
| [Strip fixtures](#strip-fixture-validation-stripfixturesvalidate) | `strip:fixtures:validate` · `strip:fixtures:oracle` | `tsv_ts::strip` departing from a fixture's output or refusal, moving a character's line or UTF-16 column or a line terminator, or not idempotent (a ratchet over known failures) · a committed expectation the oracles no longer derive, or an undeclared oracle disagreement | parity in `npm run check` (`cargo test --test strip_fixtures_tests`); the oracle check on demand (Node + `bench:install`) |
| [Strip corpus](#strip-corpus-differential-stripcorpus) | `strip:corpus` | `tsv_ts::strip` on real TypeScript panicking, breaking the position contract or idempotence, emitting no JS module, or departing from ts-blank-space's bytes or refusals outside a reviewed list | `npm run conformance` (release) |
| [Import self-check](#import-fixture-self-check-imports_self_check_tests) | `cargo test --test imports_self_check_tests` | `parse_imports` departing from the records an independent ESTree walk reads off the canonical trees the main fixture tree pins | `npm run check` (`cargo test`) |
| [Signature canonical form](fixture_overview.md#prettier-variant-system) | `cargo test --test audit_signature_canonical_tests` | a committed `audit_signature*.txt` that is not byte-for-byte what the updater writes for its passes (header, numbering, spacing) | `npm run check` (`cargo test`) |
| [Import corpus](#import-corpus-differential-importscorpus) | `imports:corpus` | `parse_imports` on real TypeScript, JS or Svelte panicking, rejecting the parse, or departing from oxc-parser's module record outside its named normalizations and a reviewed list | `npm run conformance` (release) |
| [Depth limits](./cli.md#the-stack-contract) | `test:depth` · `test:depth:napi` · `test:depth:wasm` · `build:pgo`'s addon depth gate | a construct the parse leaves uncounted (an accepted input with a wire path past either limit, whatever its stack); an accepted input whose walks overflow the stack contract's thread; a walk that recurses down a flat chain's spine — every spine shape (far more links than the nesting limit allows levels, under a wire as shallow as the document's frame) runs its walks again, in an optimized build, on a thread a small fraction of the contract's, so a frame per link overflows natively where the contract's thread still fits it; an accepted input whose walks trap or throw a `RangeError` in the WASM engine on a Node main thread (cold or tiered up, under V8's default tiering); an accepted input whose calls overflow the profile-guided N-API addon as it ships, on a worker thread sized to the contract less its margin; an accepted input whose format's output does not parse again or is not its own format (a printer-added pair the parse did not charge); a depth past a limit that is not refused by the depth error. Blind to a grammar position no catalog or sweep shape builds: the gate grades constructed shapes, not the grammar. That includes a recursion a walk reaches only from some positions — a printer that nests a doc level per link leaves the doc walks (`DocArena`'s layout and break walks) recursing only where a group measures that doc, so the flat array, indexed-access and qualified-name type chains are built a second time where one does (a type argument), and the commented non-null run, already measured at an assignment, at a call argument too; a position no shape is built at stays unseen. And blind to a per-link recursion whose frame is a few machine words — under the spine thread's size over the shortest shape's links | `test:depth`: `npm run check` (`corpus` world, `check`'s scope of the sweep); `test:depth:napi`, the shipped binaries' `napi` profile without their profile guidance (which no test build can carry), over the full sweep: publish Step 3, CI `artifacts`; `test:depth:wasm`: publish Step 6, CI `artifacts`, the release workflow's `wasm` job; the staged profile-guided addon (`scripts/pgo/addon_depth.ts`), over the full sweep's shapes: `build:pgo`, the release workflow on every platform row |
| [Fixture validation](./fixture_overview.md) | `fixtures:validate` | a fixture claim no longer holding — parser/formatter parity vs the committed files · the ORACLE itself having moved (freshness, sidecar) | both in `npm run check` (`cargo test --test fixtures_tests`, the oracles live through the sidecar) |

**How a corpus-walking audit walks.** The injection audits directly, and the as-authored ones
through the shared pristine sweep, run their per-file loop on `audit::parallel::run_pool`
(`roundtrip_audit` and `render_audit`, which call the sidecar per file, fan out through
`spawn_work_stream`, and the rest walk serially). `run_pool` is a stride-chunked pool on the
stated stack reservation, `--jobs N` held to `tsv format`'s own ceiling, folding per-worker
tallies through an order-independent merge. Two load-bearing properties follow. A worker that
panics *outside* the per-file `catch_unwind` **fails the run** rather than losing its tally,
because a lost tally can silently flip a ratchet verdict (a dropped `new` shape reads as a
false pass, a dropped sole instance of a pinned one as a false stale). And reports are
`--jobs`-invariant **by order, not merely by set**: a ratchet's key set is an order-free
`BTreeSet`, while a finding LIST ends on `audit::sweep::sort_findings_by_path`, a stable sort
that reproduces the serial walk's order byte for byte (the corpus resolves in path order and
each file is visited by exactly one worker, so the merged vector is per-file blocks that a
stable sort by path restores). Chunking is by stride because fixture sizes cluster by directory
and per-file work is quadratic in file size.

**What the fixture-tree audits format each seed AS.** Every audit that drives `tsv_debug`'s
`format_source` reads a seed in the language its extension names (a `.js` file as JS) and
names no source type, whatever the extension (`format_source::seed_reading`), so a
TypeScript or JS seed is parsed as a **module and retried as a script** if that fails
([cli.md §Multi-File Formatting](./cli.md#multi-file-formatting)) — the
`typescript/script_goal/*` inputs are ordinary seeds. Fixture *validation* is the exception:
it formats at each fixture's own `goal` marker (`fixtures/mod.rs` → `format_source` with the
goal named), so the F-rules keep grading the exact claim the fixture makes.

⚠️ **Editing whitespace in a fixture is never local to that fixture.** The three
injection ratchets — [gaps](#gap-injection-audit-gapsaudit),
[blanks](#blank-line-injection-audit-blanksaudit),
[ignore](#ignore-directive-honoring-audit-ignoreaudit) — enumerate their sites **from
the seed text**, and the seeds are every fixture file, variants included (the
[fabrication](#blank-fabrication-audit-fabricationaudit) sweep injects nothing, but its
pinned shapes are seed-dependent the same way). Whitespace you delete is a site they can no
longer probe, so a pinned bug whose only reproducer lived in that spelling stops firing and
its ratchet fails **STALE**. Restore the shape, never re-pin: a `known.txt` line is a real
bug on a work list, and dropping it retires a bug nobody fixed. Find what was lost by
running the audit with `--report` (gaps/blanks/ignore; fabrication via `--json`) against an
unmodified checkout — which also answers "did I cause this or inherit it?" — and re-home
the shape in a variant whose name describes it. A *bidirectional* shape (a space before a
bracket, the identifier glued after) fits neither bare `_compact` nor `_spaces` and needs
its own qualified variant. After any whitespace edit across many fixtures, run all four.

## Line-Comment Swallow Audit (`swallow:audit`)

```bash
cargo run --profile corpus -p tsv_debug --features _internal_audits swallow_audit                # audit all fixtures
cargo run --profile corpus -p tsv_debug --features _internal_audits swallow_audit ../corpora/collections/zzz/src  # audit a real codebase
# Also: --json, --jobs N
```

Formats files with the render-time swallow check on and reports any `//` line comment followed
by content on the same output line (silent content loss). Pure Rust, no sidecar; defaults to
`tests/fixtures`, pass dirs/files to audit real code; exits 1 on any finding. The check lives
in `tsv_lang::doc::swallow` behind the `_internal_swallow_check` cargo feature — off by default, so it is
compiled out of prod wasm/cli/ffi AND default `tsv_debug` builds (profile/perf sessions measure
production-shaped render code). The `swallow:audit` task builds it via the `_internal_audits` umbrella
feature (`_internal_swallow_check` + `_internal_comment_check`) under `--profile corpus`; `--features _internal_swallow_check`
alone still works for a targeted run. Gated in `npm run check` over `tests/fixtures`, and as
a leg of `npm run audit:corpus` over the real-code corpus + the prettier suites — where the
class actually lives (the callee-position swallow sits in ONE file anywhere).

**Coverage** is every render that appends to the output buffer — the main loop AND its
sub-renders (fill segments, the line-suffix flush), all driving one per-thread state machine.
A `line_suffix` comment is NOT exempt: two flushed at the same line break land back-to-back on
one line (`x; // c2 // c1`) and the first `//` swallows the second.

**What arms it.** ONLY a `//` (and the hashbang) can swallow — `/* */` and `<!-- -->` close at
their own delimiter, so they carry no tag and appear here only as a swallow's VICTIM. The check
is armed by a text node carrying the WHOLE comment (`line_comment_source_span`); an emitter
that spells one as `text("//") + <content>` is invisible to it, so every line-comment emitter
in tsv_ts and tsv_svelte uses the one-node form.
Out of scope, victim-direction only: content written straight to the output buffer (the Svelte
hoisted-section `<!-- -->` path), and a `//` left pending across a top-level render boundary
(each `<script>`/`<style>`/template root node is its own render, which clears the pending
state). Neither is reachable today — every Svelte `//` emitter ends its line — and the census
covers both from the output side.

⚠️ **A green `swallow:audit` does not mean "no swallows"** — it formats each file **as
authored**, so a swallow only reachable once a comment sits in some other gap is a swallow it
never provokes. The [gap-injection audit](gap_audit.md) arms this same check on its injected
formats and ratchets what that reaches, as its
[SWALLOW class](gap_audit.md#the-swallow-class). The
[comment census](#comment-census-audit-censusaudit) sees an as-authored swallow from the other
side — the comment's interior GAINS the swallowed code, a multiset imbalance — with no
instrumentation seam at all, so it covers the two seams listed above that this check cannot
reach (its first external sweep caught a live `as const` swallow this way).

## Comment Ledger Audit (`comments:audit`)

The print-once comment ledger: every comment a document PARSES must be EMITTED exactly once. tsv's answer to prettier's `ensureAllCommentsPrinted`, and the structural guard on the [detached comment model](./comments.md): nothing else *inside the model* forces a comment that the parser produced to actually reach the output. (The [comment census](#comment-census-audit-censusaudit) forces conservation from *outside* the model — content-level, registration-independent — which is what covers the comments the parser never produced at all.)

```bash
cargo run --profile corpus -p tsv_debug --features _internal_audits comment_audit                # audit all fixtures
cargo run --profile corpus -p tsv_debug --features _internal_audits comment_audit ../corpora/collections/zzz/src  # audit a real codebase
# Also: --json, --jobs N
```

Reports every comment the format DROPPED (parsed, never emitted — silent content loss) or
DOUBLE-PRINTED; exits 1 on any finding. The ledger lives in `tsv_lang::comment_ledger` behind
the `_internal_comment_check` cargo feature, compiled out and built exactly as its twin
[`swallow:audit`](#line-comment-swallow-audit-swallowaudit)'s check is (`--features _internal_comment_check`
alone works for a targeted run). Gated in `npm run check` (via `comments:audit`) over
`tests/fixtures`. The corpus walk is the same shared pristine-format
sweep — same skip buckets, and a formatter panic mid-walk is caught, counted, and named with
its input rather than killing the run (panics are reported, not gated: the panic gates own
that class).

**Model.** A format entry point (`tsv_ts::__private::format_ast_in`, `tsv_css`'s `format_css*`, `tsv_svelte`'s `format_svelte*`) REGISTERS the comment list it is about to print — that is the expectation. A doc-based printer (tsv_ts, tsv_svelte) TAGS each comment's doc node (`DocArena::tag_comment_doc`) and the RENDERER records the emit when it reaches the node; tsv_css, which writes comments straight to its buffer, records at the write. The render-time seam is load-bearing: a builder may assemble the same subtree into two `conditional_group` candidates of which one renders, so counting at build time reads as a double-print (and a comment built only into a LOSING candidate would read as printed while being lost). A `format-ignore` region — and any other raw source slice that carries comments out verbatim (a raw at-rule prelude, a glued CSS compound selector) — records a VERBATIM RANGE that counts as one emit per comment it covers; keep those ranges tight, a too-wide carve-out silently re-opens the hole.

**Scope.** Both comment carriers are registered and guarded: the DETACHED comments (the flat `Vec<Comment>` on the language root) and the AST-NODE comments — a Svelte `<!-- … -->` (`FragmentNode::Comment`) and a CSS in-block `CssBlockChild::Comment`. The latter are carried by the tree rather than by the positional model, but a printer can still drop or double-print one, so each format entry walks its tree and registers their spans; with that, `unregistered emits` is a pure registration-gap signal (0 over clean fixtures) — a nonzero count means the walk missed a container. CSS declaration-VALUE comments remain outside the model by construction — never lexed as `Comment`s at all (re-derived from source), so there is nothing to register. Everything outside the ledger's model — those value comments, and any comment a parse path consumes without registering — is the [comment census](#comment-census-audit-censusaudit)'s remit, which lexes both raw sides and never consults registration at all.

**Blind to: any position no input actually puts a comment in.** The ledger grades a document AS AUTHORED, so its verdict is only ever as strong as the corpus. A builder that emits its children's docs and never looks up a gap at all ([comments.md](./comments.md) hazard 4) drops *every* comment in that gap and still reports green everywhere the shape happens not to occur — `build_object_doc_expanded` / `build_array_doc_expanded`, which emit item docs alone, would do that on the member-chain hugged-argument route if they didn't hand a commented container to the comment-aware builder, and real code does not show it: zzz, gro, fuz_app, fuz_ui, prettier's TS+JS suites, and svelte's own source hold no comment there, so only a fixture written for the shape ([hug_arg_interior_comment](../tests/fixtures/typescript/expressions/calls/chained/hug_arg_interior_comment/)) does. `gaps:audit` is the discovery arm for that class, since it puts a comment in each gap itself. A green ledger is evidence about the corpus, not about the printer; when adding or changing an alternate-layout builder, inject a comment into each of its gaps by hand.

## Gap-Injection Audit (`gaps:audit`)

Full reference — flags, the ratchet, reading a finding, triage + re-pin workflow, scope: **[gap_audit.md](./gap_audit.md)**. Design rationale (why byte offsets and not tokens, why the ledger is the oracle, why the payload set is plural) lives in the `gap_audit` module docs.

```bash
cargo run --profile corpus -p tsv_debug --features _internal_audits gap_audit   # tests/fixtures
cargo run --profile corpus -p tsv_debug --features _internal_audits gap_audit ../corpora/collections/zzz/src
# Also: --json, --report, --by-node, --rank, --since <json>, --top N, --jobs N, --limit N, --payload <one>, --all-bytes, --update
```

Injects a comment into EVERY gap and re-runs the print-once ledger — the DISCOVERY arm
`comments:audit` can't be, since the ledger only sees a document AS AUTHORED (eight drops in
gaps no fixture covered were found BY HAND, all green on every gate). Pure Rust, no sidecar.

**Gated as a RATCHET**, not a green gate: `gap_audit_known.txt` is a machine-generated
snapshot of every shape `tests/fixtures` produces, every line a KNOWN BUG, the file shrinking
is the goal. A shape not on the list, one on it that no longer fires, or any PANIC, FAILS.
`--limit`/`--payload`/`--all-bytes`/a path narrow a run, so they skip the ratchet and refuse
`--update`. A full run over `tests/fixtures` takes minutes.

Three detectors ride the one format, all ratcheted: the ledger's DROPPED / DOUBLE-PRINTED; the
swallow check's SWALLOW — lost CODE, to which the print-once ledger is structurally blind (the
comment IS printed once); and a bare reparse's UNREPARSEABLE — the formatter's own output no
longer parses (a printer shape, or a VALID output the parser over-rejects), which neither of
the others nor any as-authored gate can reach. A holding run names the swallow and
unreparseable shares on their own lines. The shapes each class has caught:
[gap_audit.md §The UNREPARSEABLE class](./gap_audit.md#the-unreparseable-class).

`npm run gaps:audit:update` regenerates the snapshot after fixing a shape (or when a new fixture merely REACHES a pre-existing one); it refuses a narrowed run.

## Wire-Injection Audit (`wire:audit`)

```bash
npm run wire:audit                  # whitespace in heads — tests/fixtures, Svelte only
npm run wire:audit:terminators      # lone CR / U+2028 / U+2029 anywhere — same corpus
npm run corpus:compare:parse -- <path> --filter svelte --inject [--inject-terminators] [--inject-limit N]
```

**What it proves.** That tsv's parse **wire** still matches the canonical parser after
whitespace is injected into a Svelte tag or block head — `{#…}`, `{:…}`, `{@…}`. Each
manufactured input is graded against the real external oracle (`svelte.parse`), through
the same deep-diff and documented-divergence classifier `corpus:compare:parse` uses, on
both of its arms: the **loc arm** (tsv's `loc` first checked against the definition — the
reconstruction of its own span-only wire — then the oracle's `loc` under the named
tolerance rows of `benches/js/lib/loc_tolerance.ts`, which the injections reach far more
often than real code does: a newline before a binding's `:`, a destructure pattern pushed
off line 1) and the **span arm** (the span-only wire against the oracle with `loc` /
`name_loc` stripped).

**Why it exists — the shape of the hole it fills.** Every other injection or fuzz audit
grades a *formatter-side, self-referential* property (gap and blank injection check
formatting, the fuzzer no-panic + idempotency + structural reparse, round-trip that output
reparses). The wire-vs-canonical comparison is a genuine external oracle, but it only ever ran
over inputs someone had already **written** — committed fixtures and real repos. Nothing
manufactured an input and graded the resulting *wire*.

So a hand-rolled scan can be confidently wrong about a spelling no document contains: a scan
that anchors a `: T` annotation's parse assuming `x: T` is wrong for any spelling with
whitespace between binding and colon — invisible to every fixture and every real repo, because
everyone writes `x: T`. The comparison catches it the instant such an input exists; this audit
makes such inputs exist.

**What it perturbs — two families, because there are two kinds of claim to break.**

- **`ws`** — whitespace inside a head, at three kinds of position: the head's own `#` /
  `:` / `@` **marker** (does the reader assume the marker is glued to the `{`?), the start
  of each existing whitespace run (does this construct measure from the token or from the
  gap?), and each `:` / `,` / `=` with nothing before it (does it assume the two are
  adjacent?). Heads are where tsv hand-rolls its scanning — head splitting,
  binding/annotation separation, delimiter finding — rather than delegating to acorn.

  ⚠️ **The marker position is the sharpest of the three.** It is its own axis because `:` is
  in the delimiter set while `#` and `@` are not — without it the family is blind for exactly
  the two markers a placement rule reads. It is the one position where the two sides of the
  language disagree by design — Svelte's `tag()` and `read_attribute` run `allow_whitespace()`
  after the `{`, its `read_sequence` does not — so a reader mirroring either reads a byte at a
  **fixed offset** from the brace, i.e. assumes a gap of width **zero**. That is the same
  emit-set ⊆ parse-set hazard a baked-in keyword width is, one notch narrower: the formatter's
  brace normalization *closes* that gap, so the assumption is reachable from tsv's own output.
  Its yield: `<div { @attach fn}>` rejected though prettier formats it, a `{ #x in y}` the
  printer glued into a form tsv then refused to reparse, and a static `<script { #a}>` head
  whose attribute-name run folded the author's whitespace into the name (that one reaches the
  gap through a lexer TOKEN's end rather than through byte arithmetic, so it is the spelling a
  `+ 2` sweep does not find).
- **`terminators`** — a lone `\r`, `<LS>` or `<PS>` at every whitespace-run start in the
  document, head or not. These are exactly the spellings on which ECMAScript's line
  terminators and `\n` DISAGREE. tsv's `loc` counts `\n` alone across a whole Svelte
  document ([architecture.md §`loc` lines](./architecture.md#loc-lines-one-rule-per-document)),
  while Svelte counts ECMAScript's on the nodes acorn parsed — so under this family the
  oracle `loc` differences a terminator adds fall in the `two_line_classes` tolerance row
  (the other rows fire too, on the shapes the base fixture already holds), and **as a `loc`
  audit it grades little new** — though it is what exercises `two_line_classes`' model: exact inside a
  `<script>`, a band in a template island. What it grades is the **span arm** — whether a terminator in a
  head, an island or the template moves an offset — and the loc arm's **definition check**
  on inputs nothing else holds: no fixture can carry a raw `<CR>` (every parse-then-format
  entry point folds it, so such a document is not the fixed point F1 requires), and no real
  repo contains one. `\n` and `\r\n` are deliberately not injected — both classes count
  them identically, so a variant carrying one tests nothing. Document-wide rather than
  head-scoped because a terminator can move an offset anywhere in the document, and only
  a sliver of that is a head.

  ⚠️ **It grades a second axis nothing else does, and its best yield so far came from that
  one**: U+2028 / U+2029 are also members of **JS `\s`**, so this family is the standing
  probe for whether a Svelte reader asks the right WHITESPACE CLASS — the `ws` family cannot
  be (its inserts are ASCII). **Four of the five** `tsv_svelte` readers that were found asking
  a Rust whitespace class were found *by this family* — one of them turning valid Svelte into
  output `svelte compile` rejects — for 19 of the 27 signature groups it has ever retired. (The
  fifth, the printer's `lang` read, is out of its reach: only a U+FEFF exhibits it, and this
  family injects a CR and the two line separators.) Point it at any new reader, and pair a
  finding with U+0085 NEL — Rust-whitespace but not JS `\s` — as the null control.

**Coverage differs per family, and that is the whole design.** `ws` is head-scoped, so it
runs as a **CENSUS** (`--inject-limit 0`, every site). `terminators` is document-wide —
dense enough that a census costs minutes — so it stays a strided **SAMPLE** (the default
`--inject-limit 12`, a small share of its sites). Where a
run is sampled, sites are taken by even stride rather than as a prefix, so the per-file
cap spreads across the document instead of piling into its first few lines.

⚠️ **A sampled family cannot be RATCHETED, and the reason is the stride, not the key.**
The obvious pin — the diff signature, which is already computed and already the grouping
key — is stable in itself; what is not stable is *which sites a run probes*. The stride
divisor is the file's own site count, so an edit anywhere in a file redraws its whole
sample, including in text the edit never touched. Measured over `tests/fixtures`: adding
one member to one type-literal fixture — a routine coverage extension, unrelated to
anything the family grades — moved that file's probed offsets from `[7, 37, 77, 106]` to
`[7, 44, 82, 118]` and retired **12 of the terminator family's then-194 finding signatures**
as stale, with every underlying divergence intact. (194 is the reading that measurement was
taken against, kept because it is the evidence; the family's standing findings are
described below.) A ratchet would have hard-failed and been
"fixed" by re-pinning, which is the rot [gap_audit.md](./gap_audit.md) designs against
("a gate that fails per added fixture would just get turned off"). The exposure is
structural, not incidental: **96 of those 194 signatures are produced by a single base
fixture each, and 17 files carry all 96** (one alone carries 18).

A census has no divisor and no such motion — the same edit moved the `ws` census by
**zero** signatures — and it is monotone under a fixture addition, since a new file can
only add sites. So the rule is: **census ⇒ gradeable; sample ⇒ discovery only.** Making
`ws` a census was not merely a stability win, either — the sampled form found 3
undocumented files where the census found **25** (7 signature groups vs 19), which is 8x
its own findings hidden. That reading is kept because it is the evidence; `ws` is green
(the standing findings are below).

**Each variant is graded against its own base file.** A divergence the base already had
is not the injection's doing, and `tests/fixtures` deliberately contains many
`_svelte_divergence` fixtures whose whole purpose is to differ from canonical. The base
files are controls and are dropped; only the delta is reported. Subtraction is by diff
*signature*, since an injection shifts every offset after it.

**Blind spots.**

- **Svelte inputs only.** Standalone TS/CSS files are never perturbed (they have no heads,
  and their `loc` follows the same one-rule-per-document definition the `check:loc` and
  corpus legs already grade), and the `ws` family additionally reaches only heads.
- **A base that already diverges at a signature masks a new divergence at that same
  signature** in its variants. A clean base is the better seed.
- **A rejection is a finding on either side, and neither carries diffs to be found by.** A
  variant **tsv** rejects where its base parsed is an injection-introduced over-rejection;
  one the **ORACLE** rejects where its base parsed is an injection-introduced
  over-acceptance. Both are kept with their `#inj:` label — the only thing that reproduces
  them — both are baseline-subtracted on their own side (`TSV_REFUSED` / `CANONICAL_REFUSED`
  in `wire_inject.ts`), and both are listed per file in `--json`'s `errors`. Reported, never
  gated, in both directions: a deferred early error is a documented tsv posture. On
  `tests/fixtures`, `terminators` keeps a large over-rejection count even after the inherited
  ones (every `input_invalid_*` fixture's) are subtracted out — about a third of the raw count
  — while `ws` has none, against a few dozen over-acceptances (about half the raw count, the
  rest inherited).
  ⚠️ The subtraction is what makes the number readable: raw, the oracle-side count
  re-reports each `_svelte_divergence` fixture's own sanctioned over-acceptance once per
  variant derived from it, so it sizes the fixture tree rather than the injection.
  Only `both_error` — an injection that made the document invalid outright — stays a raw
  skip, being a claim about neither side.
- **`both_error` hides the over-acceptance's twin.** An injection that turns a document
  tsv accepted into one it rejects *while the oracle also rejects it* is dropped, since a
  variant no side accepts says nothing about either. A real over-rejection whose injected
  form happens to be invalid Svelte therefore never surfaces.
- **The head scan is approximate** — it counts braces without tracking strings or
  comments, so a head containing `'}'` ends early. That costs sites; it cannot
  manufacture a wrong finding.

⚠️ **`terminators` is RED by design**, like `compile:fuzz` — a discovery tool with an open
work list, not a regression gate; **`ws` is green** (below). Neither is in `npm run check`:
both need the canonical parser, so they are conformance-tier at best. Standing findings:

- **`ws`** (census: **0 files**) — the family is CLEAN, and its one standing finding asked a
  sub-parse the question: **which SOURCE did that parse actually see?**

  It is **the acorn comment DEDENT** (injected variants of the `{@const}` and
  `{#each}` binding bases): a sanctioned divergence, so those variants are excused, not fixed.
  Svelte's `onComment` strips the comment line's own indentation from every line of a
  multiline block comment's `value` (`1-parse/acorn.js`), but it measures that line in the string its reader handed acorn, and
  two readers hand it one the document does not hold (a blanked `<script>` prefix, and an
  annotation's `_ as `, which can swallow the newline before the colon). tsv measures the
  document's line — a deliberate divergence on the one line a manufacture ends, cataloged in
  [conformance_svelte.md §Comment Attachment Differences](./conformance_svelte.md#comment-attachment-differences)
  — so those variants classify under the `manufactured_line_comment_dedent` matcher, which
  admits a `value` only as an exact document-line dedent against canonical's uniform one.
  Pinned by [comment_dedent_document_line.rs](../tests/comment_dedent_document_line.rs) alone:
  formatting moves a comment off both lines (a script's content off the tag's line, an
  annotation head back onto one line), and prettier reformats a script's body through an
  ignore directive, so no fixture can hold either.

  The sibling it retired was a **comment extent clipped at a trimmed slice boundary**: bounded
  head readers handed their interior to the sub-parse whitespace-trimmed at BOTH ends, so a `//`
  that ended the interior ended where the trim did — but a line comment runs to the terminator,
  so the space in `{@html expr // c ⏎}` is the comment's own text. The census could name only
  some of the readers spelling it that way: it injects WHITESPACE, so it reveals the bug just
  where a fixture already carried a trailing `//` in that head. Defining the class by the trim
  rather than by the bases it surfaced is what reached the `{#each}` key and the `{#key}` head;
  enumerating the sub-parse ENTRY POINT's callers reached `reparse_each_iterable`, whose slice
  ends at a `{#each}` head's second `as` and which no head-shaped sweep passes over. That
  enumeration also bounds the class: the three remaining both-ends trims that feed a sub-parse
  (the `{#each}` binding's, the `{:then}`/`{:catch}` region's, the `{@const}` binding's) are
  unreachable, each guarded by an explicit rejection of the trailing comment that canonical
  rejects too. `SvelteParser::parse_ts_expression` states the rule for its callers, and the extents
  of every head — the trimmed ones and the agreeing neighbours, in one wire — are pinned by
  [head_final_line_comment_extent](../tests/fixtures/svelte/syntax/comments/head_final_line_comment_extent/),
  whose `prettier-ignore` is what makes the trigger format-stable enough to be a fixture at
  all (both formatters trim a line comment's trailing whitespace).

  Because the family is a census it is now at zero, which makes `ws` a candidate to become a
  **green gate at zero**, not a ratchet: there is nothing left to pin. Its oracle-side
  rejections are separately sized above and are currently **all documented** — all but one split
  `!==` into `! ==`, whose non-null assertion only a TS parse
  accepts (the tracked [TypeScript-mode
  gating](./conformance_svelte_ts.md#typescript-mode-gating-tracked-over-acceptance)
  over-acceptance), and one splits `?:` into `? :`, feeding Svelte's own `/\?\s*:/g` template
  rewrite (pinned in
  [`block_pattern_annotation_span.rs`](../tests/block_pattern_annotation_span.rs)).
- **`terminators`** (sampled), over `tests/fixtures` — every standing finding is a SPAN
  finding: the `loc` differences a terminator adds all fall in the `two_line_classes` row,
  since tsv's `loc` counts `\n` alone (the `{@debug}` identifier's `loc` under a lone `<CR>`
  among them). They are class-member, heritage-clause and type-literal shapes whose reading
  turns on a line break before the next token — a lone terminator is one to acorn — the family
  the `static_member_ladder` / `extends_instantiation_linebreak` matchers document for `\n`
  (and `type_args_tsc_follower`'s `+` / `-` past a line break after a type-argument list).
  (The An+B scanner now steps each grammar's own whitespace class —
  [css_boundary_whitespace.rs](../tests/css_boundary_whitespace.rs) — and leaves no `:nth-*()`
  finding.)

  The unquoted-attribute-value terminator is a **whitespace-class** question, not a terminator
  one: it must spell Svelte's JS `\s` (all nineteen non-ASCII members plus VT), not a raw BYTE
  match or a Rust whitespace class — a narrower class absorbs those characters into the value
  and turns an expression attribute into a quoted string `svelte compile` rejects. The crate's
  discipline (one class, Svelte's) is stated at the top of
  [whitespace.rs](../crates/tsv_svelte/src/whitespace.rs).

  The CSS side answers the same class the same way: the CSS parser steps the whole
  `allow_whitespace()` run (`CssParser::skip_boundary_whitespace`, and its
  comment-looping twin `skip_boundary_whitespace_registering_comments`) at every juncture
  `parseCss` has one — the stylesheet body, a style rule's block and an at-rule's, the
  selector-internal ones, the compound break, a pseudo-argument list's start and its `)`, and
  the attribute selector's interior, and a declaration's property→colon gap — and the printer
  puts the non-ASCII members back at every selector juncture, at every rebuilt block-child
  head, in the property gap, and at a block's tail (`preserved_boundary_ws` /
  `spell_gap_items`, which partition each gap between them and print its items — members and
  comments — in place, each ASCII stretch between them as one space; an attribute selector's
  tail and the property gap keep the author's tokenization outright), and at every gap of an
  at-rule prelude — its two ends, a condition's gaps, `@scope`'s and `@custom-selector`'s,
  an `@import`'s value gaps. The one known printer position that drops the run: the
  stylesheet's trailing whitespace, ratcheted in
  [css_boundary_whitespace.rs](../tests/css_boundary_whitespace.rs). See
  [conformance_svelte.md §CSS Parser Corrections (corpus-enforced)](./conformance_svelte.md#css-parser-corrections-corpus-enforced).

## Blank-Line Injection Audit (`blanks:audit`)

Full reference — flags, the ratchet, the absorb pin, reading a finding, the six invariants, scope: **[blank_audit.md](./blank_audit.md)**. Design rationale (the fast path, why a blank is graded against the injected input not the pristine, the string-interior exclusion) lives in the `blank_audit` module docs.

```bash
cargo run --profile corpus -p tsv_debug --features _internal_audits blank_audit   # tests/fixtures
cargo run --profile corpus -p tsv_debug --features _internal_audits blank_audit ../corpora/collections/zzz/src
# Also: --json, --report, --jobs N, --limit N, --update
```

Injects a blank line into EVERY code gap and grades six policy-free invariants: (1) no panic,
(2) F1 idempotency (pass 2 is a fixed point), (3) structural reparse (incl. NODE-LOSS, gated),
(4) leaf conservation, (5) ledger-clean (no dropped/double-printed comment), (6) blank-run ≤ 1
(no 2+ blank run outside a template quasi / `<pre>` / `<textarea>` / format-ignore region).
Invariants 1-4 are the shared `f1_check` (also driving `fuzz`); 5 is the print-once ledger; 6
is a region-scoped output scan. It mechanizes the blank-line handling class — the
specifier-list / array-pattern bugs. Pure Rust, no sidecar.

**Gated as a RATCHET** like `gaps:audit`: `blank_audit_known.txt` snapshots the known-bug
shapes, every line a bug; a graded shape not on the list, one that no longer fires, or any
PANIC, FAILS. Unlike fuzz/roundtrip, NON-IDEMPOTENT and every policy kind ARE pinned (born red
over a live bug family); PANIC stays absolute; STRUCTURAL-DIVERGENCE is REPORT-ONLY (fuzz-soft
parity — reported, never gated, filtered out of the ratchet, `"gated": false` in `--json`). A
FAST PATH — an ABSORBED blank reproduces the file's proven-clean pristine output byte-for-byte,
so nothing is checked — keeps it near `gaps:audit`'s one-format-per-site cost; only a KEPT
blank pays the full battery. ~30 s over `tests/fixtures`, a figure that moves with the fixture
tree.

A SECOND snapshot, `blank_absorb_known.txt`, pins the blank-DROP class the six invariants
deliberately don't grade (a silently deleted blank is its own fixed point, so F1 / fuzz /
roundtrip / ledger / census are all blind — only a prettier compare on the authored shape sees
one): every NODE-EDGE class `(node_type, left→right)` where an injected blank is absorbed
WITHOUT an authored blank already in the gap (that case is the sanctioned 2+→1 run collapse,
exempt). ⚠️ A BEHAVIOR PIN, not a bug list (`width:audit`'s stance — most absorption is
sanctioned; prettier collapses those blanks too): a NEW class is a QUESTION to triage against
prettier, never a silent pass. New and stale classes FAIL; graded only on the full default
corpus; `--report` lists every class with its reproducer.

Scope: TS + Svelte body; CSS deferred; string/template interiors excluded (a raw newline there
is lexed as content, not a gap); only format fixed points injected.

`npm run blanks:audit:update` regenerates both snapshots after fixing a shape (or sanctioning a new absorb class); it refuses a narrowed run. ⚠️ A fix routinely shrinks the **bug** snapshot while leaving its **absorb** line in place — the absorb key is a node edge and its reproducer only one of the textual shapes that key it, so a line goes stale only when nothing at that edge absorbs anymore. Grading a pinned absorb line means running the prettier compare by hand; [blank_audit.md](./blank_audit.md#the-absorb-pin--the-blank-drop-class) carries that harness and its traps — and grade the `--json` `absorb_variants` work-list (one row per class × textual shape) rather than the per-class reproducers, which under-report by a measured ~40×.

## Blank-Fabrication Audit (`fabrication:audit`)

The **pristine** counterpart to `blanks:audit`. That audit MUTATES a seed — injects a blank into a code gap and grades the response — so its subject is how the formatter reacts to a blank the author *did* write. This one never mutates: it formats the seed as authored and asks whether the output holds a blank run the input did not.

Why it needs its own gate. A fabricated blank is indistinguishable from an authored one once written, so it is silent content the author never approved — and **every other gate is structurally blind to it**:

- **F1 / idempotency** — the fabricated blank is authored as far as pass 2 is concerned, so pass 2 preserves it and the file is a fixed point. The property never trips.
- **`blanks:audit` / `gaps:audit` / `ignore:audit`** — all grade a MUTATED seed, and the first two exempt whole-file format-ignore regions outright.
- **Corpus format compare** — a fabrication prettier also makes is a match, not a divergence.

```bash
cargo run --profile corpus -p tsv_debug --features _internal_audits fabrication_audit
cargo run --profile corpus -p tsv_debug --features _internal_audits fabrication_audit ../corpora/collections/zzz/src
# Also: --json, --jobs N, --update. Well under a second over tests/fixtures.
```

Formats each pristine seed and reports every blank RUN the output holds that the input did
not, minus three structurally sanctioned layout rules. Pure Rust, no sidecar; defaults to
`tests/fixtures`. **Gated as a RATCHET** over `fabrication_audit_known.txt`, keyed by the SHAPE
of the two lines bracketing the invented blank (`{:catch` ⇢ blank ⇢ `{/await`), not by path —
so the snapshot is corpus-portable and states the bug rather than a location. Every line is a
bug; the file shrinking is the goal. Currently EMPTY (born green).

`npm run fabrication:audit:update` regenerates the snapshot after fixing a pinned shape (or
pinning a newly found one); it refuses a narrowed run.

**The metric.** Blank *runs*, not blank lines: collapsing `a⏎⏎⏎⏎b` to `a⏎⏎b` removes newlines but not the author's "there is a break here" signal. A finding is `unsanctioned_runs(output) > runs(input)`.

**The three sanctioned fabrications** are structural carve-outs in the audit, deliberately not snapshot lines — mixing sanctioned rules into a known-bug list would make "every line is a bug" false:

1. **Hoisted-section seam** — tsv moves `<script>` / `<style>` / `<svelte:options>` to canonical positions and separates each from its neighbours with a blank. The carve-out is **two-sided**: a glued `</script><div>` puts the closing tag before the run, a glued `</div><style>` puts the opening tag after it.
2. **Empty block body** — a kept-but-empty block section prints in block form, and the empty body between opener and terminator is a blank line (`{:catch error}{/await}` → `{:catch error}⏎⏎{/await}`). Sanctioned by [`empty_branch_collapse`](../tests/fixtures/svelte/blocks/empty_branch_collapse_prettier_divergence/) and [`empty_catch_multiline`](../tests/fixtures/svelte/blocks/await/empty_catch_multiline_prettier_divergence/), whose READMEs state it.
3. **Empty frozen verbatim body** — rule 2 one construct over. A body in a language tsv does not format at that position is copied out between the two delimiter lines the geometry requires, so a whitespace-only body leaves those lines with nothing between them (`<template lang="pug">⏎</template>` → `<template lang="pug">⏎⏎</template>`). Prettier's `preformattedBody` emits it identically. **All three tags reach it**, because the freeze is one rule asked at every position that has a body — a foreign `<template>`, pinned by [`template_foreign_lang_body`](../tests/fixtures/svelte/elements/template_foreign_lang_body/); a foreign `<script>`, pinned by [`nested_script_style_whitespace_only`](../tests/fixtures/svelte/elements/nested_script_style_whitespace_only/); and a foreign `<style>`, pinned by [`style_foreign_lang_nested`](../tests/fixtures/svelte/elements/style_foreign_lang_nested_prettier_divergence/). See [conformance_prettier_svelte.md §Foreign-language embedded bodies](conformance_prettier_svelte.md#svelte-foreign-language-embedded-bodies).

   **Known blind spot: the carve-out is keyed on the tag, not the lang.** The line shapes it matches strip attributes, so `<script lang="coffee">` and a plain `<script>` are one token — the sanction exempts a *formattable* body's blank too. What keeps that from being a hole is the printer, not the carve-out: a formattable body cannot reach the shape (empty → `<tag></tag>` with no newlines; whitespace-only → the single delimiter break, adjacent lines with no run between), so a blank there could only have been authored, and an authored one is already in the input count. That premise is pinned by `nested_script_style_whitespace_only` above; if it ever breaks, the arm goes quiet on the two commonest tags in the corpus rather than failing.

**A section's leading comment run is rule 1 one step removed.** Comments travel with the section, so a glued `<div>block1</div>⏎<!-- comment -->⏎<style>` puts the section's **leading comment** where the tag would be, and the bracketing shape reads `</div` ⇢ `<!--` — a blank prettier emits too. The audit reads forward from the run (`leads_section`): one or more full-line comments (multi-line ones and blank lines between them allowed) ending at a `<script>` / `<style>` / `<svelte:options>` line excuse the run, and the seam blank *between* two comments of that run is the same run read from its middle. Anything else between the comments and the tag — content, or text on a comment's closing line — refuses, which is what keeps this narrower than "a blank before some comment" (a widening refused because it blinded the audit to a whole class of real fabrications). Exercised by the `svelte/script/ordering` variants that author a comment glued to the last template node.

**A section's region-end trail is the same rule from the other side.** A `#endregion` written directly below a section travels with it and prints below it, so the section seam's blank follows the trail instead of the closing tag and the run reads `<!--` ⇢ the template. The audit reads back from the run (`trails_section`): a full-line comment (multi-line allowed) that is a region-end marker (`tsv_lang::is_region_end_marker`, the formatter's own spelling), with nothing but blank lines between it and a `</script>` / `</style>` / `<svelte:options>` line, excuses the run. Any other comment there refuses — an ordinary comment below a section stays in the template, so a blank after it would be invented — and so does a comment below ordinary content. Surfaced by the `svelte/script/ordering/lifted_run_region_trails_prettier_divergence` variants, whose sections are written between template nodes with their trails glued to the next one.

**Blind spots.**

- **Net-zero.** The metric compares counts, so a run fabricated in one place while another is dropped elsewhere in the same file nets out and is missed. Closing it needs a position-preserving alignment between input and output, which reflow (and section hoisting, which relocates blanks wholesale) makes unavailable.
- **Vacuous on fixed points.** Where `format(S) == S` the property holds by construction, so over a corpus of already-tsv-formatted files the audit adds nothing over F1. Its yield is on **pristine, not-yet-formatted** code — exactly where a first-format fabrication would otherwise go unnoticed, because every later format is a fixed point.
- **It never MUTATES, so it can only see shapes the corpus already contains** — and that is where this audit and the injection ones leave a hole *between* them rather than in either. `gaps:audit` splices a `multiline` block comment into every gap, which is precisely the payload an interior-newline fabrication needs, but its oracle is the print-once ledger: a comment that is emitted exactly once and merely grows a blank above it is not a finding there. This audit has the right oracle and never generates the payload. So a fabrication that fires only on an authoring absent from `tests/fixtures` is invisible to the pair — the [comments.md](./comments.md) hazard-5 scans were found by hand-writing the shape and diffing against prettier, at three gaps at once, with every gate green. Once such a shape is pinned as a fixture the hole closes for *that* shape (its input is a fixed point, so a regression trips F1 and this audit together); the class stays open. **Standing lead**: a mutating leg here — the injection audits' `multiline` payload, graded on blank runs instead of the ledger — is the discovery arm neither audit currently is.
- **Shape attribution.** A file trips on a count, and every unsanctioned run in *that file* then contributes its shape. So a tripped file can pin an innocent shape alongside the guilty one. Harmless while the snapshot is empty; if it fills, read a line as "a shape present in a file that fabricated", not "this shape fabricated".

## Comment-Census Audit (`census:audit`)

The whole-comment conservation gate: does every comment the author wrote survive formatting, byte-for-byte (modulo re-indent)? Per file, lex the comment trivia off the raw INPUT and the raw formatted OUTPUT — with the audit's own trivia scanners, **never** `parse().comments` — and compare the interior **multisets**, per language bucket. A drop, a duplication, a merge, or an interior rewrite is a plain arithmetic imbalance, no matter which internal layer caused it.

Why it needs its own gate: every other comment instrument reads a channel the parser controls. The print-once ledger guards what a format entry *registered*; `parse().comments` is what the parser chose to carry. A comment a parse path consumes without registering (the CSS `skip_boundary_whitespace_and_comments` class that motivated this audit) never existed as far as those instruments know — the corpus stays green **by absence**, and every corrupted output in that family was a format fixed point, so F1, roundtrip, fuzz, and the authoring audit were all structurally blind too. The census's independence from the parser's comment carrying is its entire design.

```bash
cargo run --profile corpus -p tsv_debug --features _internal_audits census_audit                # tests/fixtures
cargo run --profile corpus -p tsv_debug --features _internal_audits census_audit ../corpora/collections/zzz/src  # a real codebase
# Also: --json, --jobs N, --update. Well under a second over tests/fixtures.
```

The scanners are self-contained (`audit/census.rs`); the buckets are `ts` (TS-family files,
`<script>` islands, template `{expressions}`), `css` (`.css` files, `<style>` islands), and
`template` (Svelte `<!-- -->`, plus every open-tag NAME and `{#…}` / `{@…}` HEAD — the
template-head census, so a template node the PARSER consumed, which no wire-vs-wire compare
can see, is a MISSING here). MISSING = dropped comment / node; EXTRA = duplicated/fabricated
one; a merge or interior rewrite shows as a MISSING + EXTRA pair. Pure Rust, no sidecar.

**Gated as a RATCHET** over `census_audit_known.txt`, keyed (path, bucket, direction) —
file-level, like the compile validation ratchet (the file IS the reproducer). Born EMPTY: over
`tests/fixtures` it is the tripwire keeping closed the CSS parse-time-drop class it was argued
from. Whole-comment drops are sanctioned in exactly ONE place — the CSS CDO/CDC
`<!-- ... -->` span, which tsv (matching parseCss) discards WHOLESALE, CSS between the markers
included — and that carve-out lives in the scanner (those comments never enter the input
multiset), so a snapshot line is always a bug. Rejected inputs make no format claim and are
skipped; a format PANIC is counted, not gated (the panic gates own that class).

**The scanners** (`audit/census.rs`) are deliberately self-contained rather than driving the product lexers: TS comment *extents* depend on parser context (a regex body is opaque only because the parser said "regex here"), so a raw `next_token` loop mis-lexes real code — and an instrument sharing the product lexer's extent rules would inherit its bugs. TS handles strings, template literals (interpolation stack included), and regexes via the classic previous-token heuristic; CSS handles strings and unquoted `url()` opacity; Svelte is a lexical mode machine — `<script>`/`<style>` raw-text islands bounded by the first matching close tag (exactly Svelte's own rule, so a `</script>` inside a JS string bounds identically), `<textarea>` content as RCDATA (only a `{...}` is live there — a `<!--` is text — bounded by the first `</textarea` at a tag boundary), `{...}` expressions in text, attribute, and quoted-attribute-value position, block sigils stepped over so `{/if}` is never a regex head. Interiors normalize by **exactly the line-edge trim the printer is licensed to make, which is a different trim per comment KIND** — prettier's `printComment` transcribed, since that is what tsv mirrors: a line comment (and the hashbang) is emitted `.trimEnd()`-ed, so its trailing edge is trimmed; an *indentable* block (`*`-aligned) reindents, so each of its lines is trimmed both ends; and every other block — single-line, or multi-line and non-indentable — plus a Svelte `<!-- … -->` is emitted verbatim and gets **no trim at all**, so every line edge there is content. The class is JS `\s` (`tsv_lang::is_js_whitespace`), because the trims it models are `String.prototype.trim*` calls; a `<CR>` fold runs first, through the format path's own `normalize_carriage_returns`.

**Where the yield is.** Over `tests/fixtures` the gate is a cheap standing tripwire; the discovery arm is external corpora. Its first sweep over the prettier suites found a live `as const` **code swallow** (`(1 // comment⏎) as const;` → `1 // comment as const;` — the code after the paren pulled into the comment) plus four line-comment **merge** sites (`// a⏎// b` → `// a // b`, the second comment demoted to text) — all invisible to every other standing gate. Point it at real code after any parser/printer comment change.

**Blind spots.**

- **Position-blind by construction.** The multiset compares interiors, not placements — a comment relocated anywhere in the document (even to a semantically wrong place) balances. Placement is `binding:audit`'s and the fixtures' remit.
- **Same-content cancellation.** A dropped `// x` plus a fabricated identical `// x` elsewhere in the same file nets zero, the same net-zero blindness `fabrication:audit` documents.
- **Instrument-symmetry residue.** The scanners misread rare shapes (a regex after `)`, post-`}` division) — but they misread input and output with the same eyes, so the phantoms cancel. A false positive needs the formatter to rewrite text the scanner misreads *differently* across the two sides. The one such rewrite seen is a paren STRIP or a literal normalization at a `/`: `(f<T>) / 2` → `f<T> / 2`, `(a!) / 2` → `a! / 2`, `1. / 2` → `1 / 2`, where the plain previous-token rule divides on the authored side and opens a regex on the printed one. So the TS scanner reads those operand ends itself — a `!` and a digit's trailing `.` leave its state as they found it, and a `>` that closes a type-argument list ends a value.

  Which `<`…`>` pair is a type-argument list it decides by the printer's **canonical spelling**, not by the grammar: a `<` GLUED to the value before it opens one and a `>` glued to the byte before it closes one, while a spaced `<` or `>` is an operator. tsv's printer, like prettier, prints every type-argument list glued and every comparison spaced, so the formatted side reads each one right by construction, whatever sits between the two delimiters — the rule never asks what the bytes between them could be. Around it, only what is cheap and holds for any spelling: a tracked `<` is forgotten when the brackets it opened in close, at a `;` or line break at its own nesting, and at a logical `&&`, `||` or `??`, which no type spells; an arrow's `=>` never closes one; and a spaced `>` retires the `<` it answers without closing it.

  The rule's price is an author's **non-canonical spelling**, which the scanner misreads on the input side alone — so it reports in the same direction whichever way the misread runs: the misread swallows the comment on the input side, a KEPT comment reads as EXTRA (a false positive, loud) and a DROPPED one balances (a false NEGATIVE, silent — the danger direction). Two spellings do that. A **fully glued comparison** with no logical operator between its delimiters (`x = a<b()>/'/.test(d); // c`, printed `a < b() > /'/…`) reads as a list, so the regex after its `>` reads as a division and a quote in it opens a string that swallows the comment; the pre-rule census, which read every `>` as an operator, caught those drops. **Type arguments spaced on either side** (`x = f < T > / 2; // c`, `f<T > / 2`, printed `f<T> / 2`) read as a comparison, so the division after the `>` opens a regex that swallows the comment; the pre-rule census missed those drops too, though it flagged fewer of their kept twins. A glued `<` answered by a spaced `>` (`a<b && c > /'/`, `a<b() > /'/`) is read right, and so is a type-argument list the author wrapped in parens with spaces inside (`(f < T >) / 2`), which the `)` settles.

  Measured with a formatter build that drops every comment carrying a marker, over generated grids of comparison and type-argument shapes (type literals with method, call, construct and accessor signatures, `new` / `abstract new`, `keyof`, `typeof`, `readonly`, `infer`, `asserts`, `unique symbol`, leading bars, `typeof import(…)`, and comparisons whose `<`…`>` run holds a type keyword, a call, an object literal's method, a conditional, arithmetic or logical expression) in `.ts`, Svelte `<script>` and template expressions: on every cell spelled as the printer spells it, no drop the pre-rule census caught went unseen and no kept twin was flagged; every miss and every false positive the grids produced sits on the two non-canonical spellings above, save one canonical shape: a type-argument list whose last token is a block comment (`x = f<T /* b */> / 2; // c`), whose `>` follows `*/` and so does not read as glued — the division after it opens a regex that swallows the comment on both sides, a false negative the pre-rule census shared. That is a bound on what the grids generate, not a proof.

  One more one-sided cost: a type-argument list the author broke across lines at its own nesting and divided (`f<⏎A⏎> / 2`, printed `f<A> / 2`) reads as a comparison on the authored side only — the price of forgetting a `<` at a line break, kept because an authored glued comparison ended by ASI needs it (`let k = a<b⏎let m = c>/'/.test(d)`).
- **As-authored only.** Like every pristine audit, a drop in a gap no corpus file puts a comment in stays invisible — `gaps:audit` is the injection arm for that class (with the ledger, not the census, as its oracle).
- **The kind-aware trim is per KIND, not per BUCKET.** `is_indentable_block_comment` has exactly one printer *emitter* behind it — `tsv_ts`'s `build_comment_doc` (its other callers, via `tsv_lang::is_indentable_block`, are layout gates that reindent nothing) — so the reindent licence the Block arm grants belongs to the TS printer alone. A `*`-aligned comment in the **css** bucket gets it too, where the CSS printer in fact emits every comment verbatim (conformance_prettier_css.md §CSS: Comments, "the comment interior stays verbatim"). Nothing rewrites there today, so this hides no live bug; it is why a future CSS comment re-indent would land silently.
- **The Svelte scanner's own attribute terminator is ASCII.** `scan_svelte_tag`'s unquoted-value run stops at `[ \t\n\r>{]`, where Svelte's `regex_invalid_unquoted_attribute_value` spells that class as JS `\s` — so a comment after a non-ASCII-separated unquoted value (`<div a=x<NBSP>/* c */>`) is read as part of the value and never counted. Symmetric, so it cannot false-positive; it is a blind spot at exactly the spellings where the parser's own terminator is the wider one. The scanners are deliberately self-contained (above), so the fix is a deliberate one, not a share.
- **An indentable block's first and last lines are over-trimmed.** prettier trims line 0's trailing edge and the last line's leading edge only, and so does tsv's emitter — but the census trims both ends of every line, so a rewrite of line 0's *leading* run or the last line's *trailing* run balances.

`npm run census:audit:update` regenerates the snapshot after fixing a pinned loss site (or pinning a newly found one); it refuses a narrowed run.

## Print-Width Audit (`width:audit`)

The only gate that measures a **column**. [conformance_prettier.md §Print Width Philosophy](./conformance_prettier.md#print-width-philosophy) says tsv treats `printWidth` as a **hard limit** where prettier treats it as a soft target — *a line tsv can break is a line tsv does break* — and this audit is what measures that claim. It formats each seed and measures every output line.

Why it needs its own gate: **every other gate is blind to an over-width line, by construction.**

- **F1 / fuzz / round-trip** — the over-width output is a *fixed point*; formatting it again reproduces it byte-for-byte, and it reparses.
- **comment ledger / census** — nothing is dropped, merged, or rewritten.
- **gaps / blanks / fabrication / swallow / ignore injection** — these perturb comment gaps, blank lines and directives; none measures a column.
- **`corpus:compare:format`** — grades *against prettier*, and on the widest shape prettier emits the over-width line **itself**, so the oracle vouches for the bug.
- **`authoring:audit` / `paren:audit`** — ask for one fixed point per document, not a good one.

Two real bugs (the mid-run comment weld and its leading twin) shipped an over-width line — one of them also non-idempotent — with `npm run check` green throughout.

```bash
cargo run --profile corpus -p tsv_debug --features _internal_audits width_audit
cargo run --profile corpus -p tsv_debug --features _internal_audits width_audit ../corpora/collections/zzz/src
# Also: --json, --jobs N, --verbose (every line, not the per-shape rollup), --limit N, --update.
```

Reports every output line over `PRINT_WIDTH`, rolled up by shape; pure Rust, no sidecar, no
instrumentation feature. **Gated as a RATCHET** over `width_audit_known.txt` — a no-new-KINDS
gate, NOT a debt list: unlike gaps/blanks, "zero" is not the target, since most over-width
lines are the overruns §Print Width Philosophy sanctions. A shape found but not pinned FAILS; a
pinned shape that stops firing FAILS. A narrowed run (explicit paths / `--limit`) reports and
exits 0 without grading — the snapshot pins the full default run — and says so, so it cannot
read as a green gate.

`npm run width:audit:update` regenerates the snapshot; it refuses a narrowed run.

**Seeds are the whole tree, and that is load-bearing.** Measuring `input.*` alone would have caught neither motivating bug: tsv holds the *correct* form stable, so the overrun appears only when formatting an **alternate authoring**. The audit therefore sweeps every file under `tests/fixtures` — `unformatted_*` / `*_variant_*` / `output_prettier.*` siblings included — and **formats** each rather than measuring it as committed. Verified, not assumed: with the mid-run comment fix reverted, all seven extra over-width lines came from `unformatted_ours_compact.svelte` and `divergent_variant_packed.svelte`, and the `input.*` side did not move at all.

**The key is `head…tail`, and the tail half is why it works.** A shape is the language bucket plus how the over-width line opens and ends. The head alone does **not** discriminate — measured against the reverted fix, a head-only key produced *no* new shape, while `head…tail` produced `IDENT…-->` (a long word running into a comment), which is exactly what that bug emitted. Identifiers collapse to `IDENT` so an ordinary rename does not churn the snapshot.

**A third component, `inner`, keeps a weld out of the fattest shapes.** The two ends put a whole comment and two comments *welded onto one line* in the same bucket: `<!-- a -->` and `<!-- a --><!-- b -->` both open `<!--` and end `-->`. That matters because the fattest shape is exactly that one — measured over `tests/fixtures`, `<!--…-->` carries nearly half the over-width lines, and **every one of them is a single whole comment**. So its members are all *forced* overruns (tsv never rewraps a comment interior), and a weld is the only bug the silhouette could ever hide — the same class the trailing-run comment emitters have produced before, and one the ledger, census, F1 and round-trip are all blind to. `inner` records whether a `-->` or `*/` closes before the line does (`-` when none), rendered spliced (`head…-->…tail`). It costs **one** shape over `tests/fixtures`: the `IDENT…WORD` lines that were mid-line comment glue split off from the ordinary ones, and `<!--…WORD` becomes `<!--…-->…WORD` outright. Neither marker can occur inside the comment it closes, so a whole comment never reads as a weld.

⚠️ **What a non-`-` `inner` means over real code is NOT what it means over `tests/fixtures`.** Over `tests/fixtures` the interior closers are the two `-->` weld shapes just described (`<!--…-->…WORD` and `IDENT…-->…WORD`) plus two genuine interior comments — a `<!-- prettier-ignore -->` inside a `<pre>` (`<pre…-->…>`) and a block comment in a CSS at-rule prelude (`@…*/…WORD`) — and no JSDoc-cast or string-interior kind occurs there. Over real code (`../svelte/packages/svelte/src` + `../zzz/src`: 1,255 overruns, 91 shapes) they mint 13 shapes / 24 lines, and reading every one of those lines splits them two ways:

- **9 shapes / 13 lines are minted by a genuine interior comment that is not a weld** — overwhelmingly the JSDoc cast (`… /** @type {T} */ (expr) …`), which really does close a block comment mid-line. `inner` is reporting the truth; it just isn't reporting a bug.
- **4 shapes / 11 lines are the mirror false positive** — a `-->` or `*/` inside a *string*, *template*, *regex*, or the text of a `//` comment, read as interior with no comment involved. Only one of the four is the template-literal case (Svelte's migrator building `<!-- @migration-task … -->` text); string literals, regex literals and comment text produce it too.

Two of those nine are **mixed**, which is the silhouette doing what a silhouette does rather than a defect: one holds a real cast on one line and template-built comment text on another, and one holds both on a single line (a real `*/` cast inside a template whose `-->` is text). So the split above is per-shape, and a shape is not a homogeneous cause.

So the triage note in the snapshot header holds — a new `inner` shape is a **question**, not a verdict — but the likeliest answer on JS is "a JSDoc cast", not "a template built comment text". The gate pays nothing either way: it grades only the default corpus, a run pointed elsewhere reports without grading, and a false one surfaces as a new shape to triage rather than a wrong verdict on a pinned one.

⚠️ **A rejected design worth not re-deriving: the render-time hook.** The tempting version instruments the renderer — a break opportunity *is* a `Line` doc node, so "an over-width line that still held a flat `Line`" needs no lexing and no carve-out list, and forced overruns (a comment, a string, a `<pre>` body: all atoms with no `Line` inside) stay silent by construction. It was built, unit-tested, and **rejected on evidence**: it is blind to exactly the class it was built for. The mid-run comment bug *removed* the break point — it baked the boundary space into the preceding word — so there was no unspent seam to find, and reverting the fix left that check reporting **zero** while the output grew seven over-width lines. A missing seam is invisible to a check that looks for unspent seams. Re-test against a reverted fix before reviving it.

**Blind spots.**

- **Not a bug list.** A pinned shape is a *kind of line that exists*, not a defect. Triage a new one against §Print Width Philosophy before pinning it; the sanctioned overruns are real and numerous (hundreds of lines over `tests/fixtures`, dominated by fixture prose headers a formatter never rewraps).
- **Shape collision — the residual blind spot, and it is NOT closable by a fourth key component.** A width bug whose line happens to open, close inside, and end like an existing pinned shape passes. The key is a silhouette, not a proof: it catches new *kinds*, and a same-kind regression needs a fixture. The risk is concentrated — the fattest shape holds nearly half the lines and the top three close to two-thirds. `inner` (above) drains the specific bug class the fattest ones could hide; what remains is a *breakable* line — one with a real seam tsv failed to take — landing on a pinned silhouette. No further component separates that, because **nothing in the finished text distinguishes a seam tsv declined from one it never had** — a property of the artifact being measured, not a gap in the key, so no silhouette engineering reaches it. The rejected render-time hook (above) tried to read the seam instead of the text, and is blind for its own, worse reason.

  Worked example, from triaging this audit over real code: tsv granted the flat test-call layout to `test('<long name>', (a, b) => { … })` and broke the callback's *parameter list* to chase the width, where prettier keeps the parameters flat — and to two 3-argument shapes prettier's `isTestCall` excludes outright, where prettier breaks every argument out and holds 100 (see [conformance_prettier.md §Print Width Philosophy](./conformance_prettier.md#print-width-philosophy)). Those emitted an over-width line ending in `(`, whose shape is `svelte IDENT…(` — **already pinned**, so the ratchet stayed green on all of it. That is the blind spot behaving exactly as described, and the only thing that reached it was a fixture with a parameterized callback: `test_functions`, the fixture that pins this layout, uses only parameterless ones, so the two cases are held by [test_functions_params](../tests/fixtures/typescript/expressions/calls/test_functions_params/) and [test_functions_timeout](../tests/fixtures/typescript/expressions/calls/test_functions_timeout/) instead.

  So **a same-kind regression needs a fixture**, and the ratchet's job is new kinds: read this audit's real-code output as a *triage list* for finding those fixtures — which is what produced the example above — never as a verdict.
- **Vacuous on a corpus with no wide lines.** `FIXTURES_FORMATTED_MIN` guards the file count, not the line count.

## Ignore-Directive Honoring Audit (`ignore:audit`)

The mechanized discovery of unhonored `// prettier-ignore` / `format-ignore` positions. Recognition is centralized (`tsv_lang::is_format_ignore_directive`), but *consumption* is a per-node opt-in the printer makes at scattered sites — any position without one silently reformats an ignored construct, which prettier-authored code does not expect. This audit turns the guess-list of suspected positions into a computed ledger, the way `comments:audit` structurally guards the per-site `owned_by_node` model rather than trusting each site by inspection. Design rationale lives in the `ignore_audit` module docs.

```bash
cargo run --profile corpus -p tsv_debug --features _internal_audits ignore_audit   # tests/fixtures
cargo run --profile corpus -p tsv_debug --features _internal_audits ignore_audit ../corpora/collections/zzz/src
# Also: --json, --report, --jobs N, --limit N, --update
```

Per candidate node that leads its line (inside a `code_regions` JS span), the audit prepends
`// prettier-ignore` on its own line and DOUBLES the node's interior structural spaces
(reformat-removable; string/template/comment/regex interiors excluded), formats, and grades
six checks:

1. **honoring** — the perturbed slice survives verbatim (absent ⇒ UNHONORED at the node's AST
   position `{parent}.{field}`);
2. **stability** — the accepted output formats to ITSELF on a second pass (else UNSTABLE — the
   freeze-on-pass-1/inert-on-pass-2 relocation class);
3. **scope** — the same injection with every structural space OUTSIDE the node also doubled
   formats byte-identically to the primary output (else OVERFROZEN — over-freezing otherwise
   reads as "honored");
4. **trailing inert** — the directive appended to the END of the preceding line instead does not
   freeze the node (else TRAILING_FROZEN — the decided placement floor: a directive freezes what
   follows it only when alone on its line; trailing an opening `{`/`[`/`(`/`<` is inert too);
5. **output reparse** — the accepted output still PARSES (else UNREPARSEABLE — a freeze that
   dropped a required paren pair or welded the frozen `;` onto a trailing `//` emitted a dead
   document; per candidate, like honoring, and a dead output takes no second pass);
6. **trailing honoring** — on a statement of a statement list that ends its line, the directive
   appended to that line freezes it, in an output that is a fixed point (else TRAILING_UNHONORED).

Checks 2-4 run only on the span-maximal node beginning on each line — the directive binds to
the OUTERMOST construct beginning there, so a narrower same-line candidate would grade that
decided wider freeze as a finding. Honoring stays per-candidate. At most 6 formats + one bare
parse per injection, cheaper than `blanks:audit`'s F1 battery. Pure Rust, no sidecar.

**Gated as a RATCHET** (like gaps/blanks): `ignore_audit_known.txt` pins the known findings
per (KIND, position). Keyed by AST position, so every site of a position rolls up to one line;
a "covered" position can still appear when an uncovered SUB-PATH of it (e.g. an object
property nested in a member chain) doesn't honor. A NEW (kind, position) pair, a STALE one (no
longer fires), or any PANIC (a crash on the injected directive — unpinnable) FAILS. ⚠️ Unlike
gaps/blanks, the file is NOT a burn-down list: the head families (list items, value heads,
paren / assignment / statement / declaration heads) are closed, and the remaining UNHONORED
positions are predominantly expression-INTERIOR — a directive written mid-expression, rare in
authoring and a position where prettier's own behavior is emergent rather than designed — held
under a standing SANCTION rather than queued for opt-ins. Lines outside that class (the
UNSTABLE relocation transients, a few non-interior positions) remain ordinary pinned bugs.

**Excluded candidates.**

- **A Union/Intersection** (paren-transparently): Rule A freezes only its first member at a
  single-child head, so the whole-node substring check is the wrong expectation there — the
  member-level positions (`TSUnionType.types` / `TSIntersectionType.types`) carry that
  placement. A closed line at a single-child head (e.g. `TSTypeAliasDeclaration.typeAnnotation`)
  means only its non-composite sites honor; union-typed LIST members (whole-member freezes) also
  go untested by the skip and ride on the member-freeze fixtures.
- **A statement whose declaration's decorators precede it** (a decorator-first
  `@dec⏎export class C {}` or `@dec⏎export declare class C {}`): the gap before `export` is
  inside the decorated declaration, where a directive is inert in prettier and tsv alike
  (conformance_prettier_ignore.md, the decorator→declaration gap).

**Scope.** JS positions only (the TS `//` directive over `code_regions` — standalone
`.ts`/`.svelte.ts` + Svelte `<script>`/`{expr}`). CSS `/* prettier-ignore */` and Svelte
template `<!-- prettier-ignore -->` are a follow-up — the template one has the most reach of any
uncovered surface, because there the gap between the directive and the node it freezes is
itself whitespace the printer emits, so getting it wrong is render-visible rather than a layout
choice (conformance_prettier_ignore.md §Format-ignore directive). Whitespace-perturbation only
(a quote/paren-only reformat is invisible — curated fixtures backstop those positions); only format fixed points injected.

`npm run ignore:audit:update` regenerates the snapshot after adding a printer opt-in (a now-honored position goes stale → drop its line) or fixing a misbinding, over-freeze, or relocation transient; it refuses a narrowed run.

⚠️ **Blind spot: this audit injects a DIRECTIVE, `gaps:audit` injects a COMMENT, and
neither injects the pair — so a bug that needs both is invisible to both.** Live case,
since fixed: an object property under `prettier-ignore` whose value carried
a comment inside a *stripped* paren shell (`a: (b /* x */)`) had that comment printed by
the frozen slice AND re-claimed by the trailing-comma seam, so the run **grew by one copy
on every pass** — unbounded duplication, and non-idempotent. Both ratchets stayed green: an
injected directive alone finds no interior comment to duplicate, and an injected comment
alone never freezes. Closing it needs a seed that already carries the comment, which is what
the fixture `expressions/objects/prettier_ignore_property` now does. The one standing
instrument that composes the two is `fuzz:audit`, whose token dictionary carries
`// prettier-ignore` — a fixed-seed SAMPLE, not a sweep. Until the two injections compose
here, **treat a freeze site paired with a comment seam as ungated** and check it by hand —
the anchor rule is `Printer::element_claim_anchor`.

## Build-Fanout Audit (`fanout:audit`)

```bash
cargo run --profile corpus -p tsv_debug --features _internal_audits build_fanout_audit
# Also: --json, --update (re-pin; refused on a narrowed run), --filter <substr> (diagnostic:
# only the inputs whose name contains it; the ratchet is not graded)
```

Guards the O(1)-doc-builds-per-source-node invariant, and the work a format does beside its
builds. Two parts.

**The doc-node growth leg.** A builder that assembles `conditional_group` candidates by
RE-INVOKING the recursive builder on the same nodes — instead of building the subtree once and
reusing the DocId — grows the doc-node count exponentially in nesting depth (hang/OOM on a
deeply-nested but ordinary file). This leg builds synthetic nested inputs at increasing depth
along one axis per candidate-building construct, failing if the doc-node count grows faster than
~depth^3:

- **Svelte** — elements, {#if}, {#each}, {#await}, the sibling-`>` dangle, glued inline-element
  runs and element→block dangles nested behind block-holding wrappers (each compact and
  authored-multiline), {#snippet}, {#key};
- **TS** — member chains, ternaries (bare and as a call argument), conditional types, nested
  calls, nested assignments, arrays of callbacks, and the expand-last arrow family: plain,
  multi-arg, `new`, chain, object-body, conditional-body, `function`, a comment between `=>` and
  the body (own-line before an object, block or call body; glued and broken after before an
  object), and curried, the last in untyped / typed / `new` / chain / object-TERMINAL spellings,
  the object-terminal one again in single-argument, multi-argument and chain forms; and
  long-curried calls (`f(a, b)(c)`), nested through the outer call's argument, along one curried
  run, and as a member chain's curried tail.

An axis earns its place by REACHING a builder no other axis does; the curried axes came from
real 2^depth regressions that the family as it then stood could not see. This leg is a hard
gate: it fails past that bound (or past the doc-node cap), and `--update` refuses to pin while it
does.

**The counted legs.** The growth leg sees only what compounds in the doc-node count. The other
legs read deterministic counters instead — `tsv_lang::fanout_probe`, compiled in by the `_internal_audits`
feature and absent from every shipped build (each call site is an empty inline function without
it; with it, a relaxed load until this audit arms the counters). The counters are:

- **builds** — one per call of the TS printer's expression (non-leaf), type and statement build
  dispatch, keyed by the node's dispatch, kind and span, so the count per distinct node is the
  rebuild multiplicity;
- **walks** — one per node visited by the doc walks outside the renderer (`holds_line_suffix`,
  `can_break_walk` (behind `can_break_inner`), `suffix_walk`, `last_leaf`,
  `leaves`, `flatten_lines_impl` and its loop, `replace_subdoc_walk`, `glue_walk`, the leading-edge walk's
  frames, `edge_emission`);
- **scans** — one per `source_scan::skip_trivia` call: the parsers' lookaheads and the printers'
  trivia-aware scans alike (the armed run covers the parse); the hopping scans, which skip
  non-opener bytes without asking it, are not counted;
- **predicates** — one per step of a printer predicate where a blowup no other counter saw was
  found: the type printer's leading-edge shell descents (`head_stripped_paren_shell_step`, whose memo hits are not steps,
  `leading_edge_shell_step`, `stripped_paren_hang_has_leading_run`), the statement-list comment-run
  lookahead (`comment_leads_next_item`), the trailing-run line walk (`TrailingLineRef::take`,
  behind every trailing run and its in-source cursor), the Svelte root inline-run lookahead
  (`detect_root_inline_run`), and the TypeScript parser's chain-link spine walks
  (`spine_first_call` and its bounded twin, `Parser::call_link_units` and the memo walks past
  their bound), which price every member, `!` and call link of a chain;
- **nodes** — one per doc node the arena allocates (`DocArena::alloc`, the one allocation site),
  whichever printer asks. Budgeted, not graded: the work leg reads the arena's length instead.

The legs, and the inputs they run over:

| leg | fails when | threshold's basis (the `../corpora` snapshot's TypeScript files) |
| --- | --- | --- |
| **multiplicity** | one AST node is built more than 32 times, or the builds exceed 4× the distinct nodes built | the corpus's worst file builds one node 9 times, and 1.73 builds per node (p99 1.51) |
| **density** | the doc has more than 8 × bytes + 2,000 nodes | the corpus's densest file (≥ 2 KB) builds 0.69 nodes per byte (p99 0.49) |
| **work** | a counter (doc nodes, builds, walks, scans, predicates) grows faster than n^2 across a nesting sweep's last doubling (n = 8, 16, 32), or than n^1.3 across a flat run's (1,000, 2,000, 4,000), a chain's links or a linear nest's depth (n = 8, 16, 32, 64, 128) — 0.25 over either exponent tolerated, and a counter under 4,096 at the top point never failing | a walk or scan over each level's subtree from each level is quadratic in nesting; a sibling run's work must stay linear, and so must a nest whose levels never reach into a deeper level's subtree. A quadratic's lower-order terms read a little above 2 across a doubling (the mixed-precedence chains' scans, up to 2.03) and settle at 4.0× per doubling further out; a cubic reads 3. The chain sweep runs to 128 links so a quadratic of under 4 units per link squared clears the floor, and its last doubling sits near the asymptote: the real chains no bug is known in read at most n^1.01 over 64→128 (a chain the parser refuses past 32 or 64 links ends its sweep there, with the floor's coarser reach) |

- the depth-limit gate's **whole** generated catalog (`tsv_debug::depth_shapes`, its full
  sweep: the named shapes, the grammar POSITIONS, every link pair and the seeded triples behind
  every head, the commented links, the prefix and decorator sweeps) — the same generator the
  gate imports, so the two gates grade one catalog. Multiplicity and density at n = 10;
  the work sweep at 8/16/32 (a depth the parser refuses ends the sweep). A shape a spine limit
  may end whose repeated unit has no closer is a run of chain links, not nesting, swept to 128
  links and graded on the flat exponent: each link is a sibling of the one before it to the
  printer. A
  combination the parser rejects is skipped and counted;
- a shape per **known blowup** (`bug_inputs` in `build_fanout_audit/legs.rs`), which a fix must
  turn green — a hand-written shape that stops parsing fails the run;
- **linear nests** (`linear_*`): template literals nested in each other's interpolations — plain,
  tagged, behind a call, and in a Svelte template expression. Each level flattens its
  interpolation onto one line over the inner levels' already-flattened docs (`DocArena::atomize`
  takes an atomized subtree as it stands), so its work is graded on the flat exponent over the
  chain sweep's depths, as a chain's links are;
- **flat runs** no bug is known in (statements, array elements, object members, call arguments,
  one source line of statements / object members / call arguments / class members each holding a
  block comment,
  a binary chain, union members, template parts, class members, Svelte elements, blocks,
  attributes and text, CSS rules, declarations and selectors) — the work leg's linear baseline;
- each doc-node-growth construct at its deepest depth (multiplicity and density only).

Every format runs under a work budget (`BUDGET` in `legs.rs`): the counter call that takes a run
past it panics with `fanout_probe::BUDGET_EXCEEDED`, caught here, so an exponential shape stops
while it is still small — a stopped run fails the leg it was measuring. The node budget
(`NODE_BUDGET`, also the doc-node growth leg's cap, armed there too) bounds every doc's memory,
however it is built, well above the largest doc any shape builds; it is the audit's memory
backstop, and the only one — no allocator cap sits under it. A panic is a finding at the size
it first appears, the graded point or any deeper one. The whole run takes a few seconds.

**A ratchet over the known failures.** The counted legs grade against
`fanout_audit_known.txt`: one line per failing (leg, shape), with the cause it reproduces, a
short kebab-case key. A key pins only with a cause beside it — `KNOWN_CAUSES` in `legs.rs` names
them, by the shape's prefix or its whole name — so a NEW blowup fails as unpinnable until
someone names it;
a panic never pins. A fix turns its lines stale; `npm run fanout:audit:update` re-pins,
removing them, and refuses a narrowed run.

A bug the generated sweep reproduces across many shapes is a **family** (`KNOWN_FAMILIES`),
pinned as one line whose shape column is the family's label; the report still lists every
member. A family explains one thing: the work exponent of one counter, on shapes of one growth
whose names hold one of its needles, up to a ceiling. The one family today is the chain links
holding a `<` or `<<` (`type-arg-lookahead`: each sends the parser's type-argument lookahead
over the rest of the chain), its `scans` up to n^2.25. Any other finding on a member — another counter, a steeper
exponent, a stopped run, a multiplicity, density or panic finding — keys on the shape's own
name, which no cause names, so it fails as NEW and `--update` refuses to pin it. What a family
cannot tell apart is a new bug of the same signature: a quadratic in `scans` on a shape the
needles name reads as the known one — a member whose scans were linear joins the family
silently, and one already in it shows only where the two compound past the ceiling. A fix of
the family's bug that leaves one member quadratic keeps the line.

**What it is blind to.**

- **Work no counter sits on.** The renderer and its fits walk are not counted, nor the parsers'
  work outside `skip_trivia` and the chain-link spine walks, the comment lookups, or any printer
  predicate beyond the ones above; a blowup there shows as time alone. The predicate counter exists because the known blowups (the type
  leading-edge descent, the two flat lookaheads, the parser's per-link spine walk) were invisible to the rest — when a time-only
  blowup is found, put a counter where it lives and add its shape.
- **Builds no dispatch counts.** Only the TS printer's expression, type and statement dispatch
  count builds, so a leaf, the internals of a binary or member chain, and every Svelte and CSS
  builder are invisible to the multiplicity leg, seen only by density and the node budget; the
  alternate layouts a chain printer assembles do not re-enter the dispatch either.
- **A shape no input builds.** The legs grade constructed shapes: the depth catalog's positions
  and link combinations, the known bugs and the flat runs. A rebuild that needs two constructs
  composed, or a sibling run of a kind not listed, is not reached.
- **A flat constant factor.** An eager build a later branch discards — `let x = build_…(…)`
  bound before a `match`/`if` whose arms don't all use `x` — costs a fixed 2× at that one site
  and never compounds; it stays under the multiplicity ratio. The tell is syntactic, not
  empirical; grep the shape rather than waiting for a profile.
- **A log factor.** The flat exponent's tolerance passes n log n (1.22 over a chain's 64→128,
  1.13 over a flat run's 2,000→4,000) by design, and n log^2 n too (1.44, 1.25).
- **Quadratic nesting.** The work leg passes n^2 over nesting by design — each level walking its
  subtree is ordinary — so a quadratic that matters only at depths past the sweep is not a
  finding.

## Raw-Find Scan Audit (`scan:audit`)

```bash
cargo run -p tsv_debug scan_audit            # audit (exit 1 on any violation/stale)
cargo run -p tsv_debug scan_audit --list     # enumerate every scan site
# Also: --json
```

Guards against new raw position-anchoring substring scans over source. A raw
`self.source[..].find(delim)` can match the glyph inside an enclosed comment/string and drop
content (the "Comment-Aware Delimiter Scans" bug class); the fix is the trivia-aware cursor
(`tsv_lang::source_scan`). It flags every `find`/`rfind`/`match_indices`/`rmatch_indices`
(non-closure pattern) in the four language crates and fails on any not in the reviewed,
categorized in-code allow-list (ALLOW). A new scan must move onto the cursor or be consciously
allow-listed; a migrated/reformatted scan must drop its now-stale entry (the list mirrors the
live sites exactly). Out of scope: closure `.find(|…|)` (iterator/predicate), counting/existence
checks, and hand byte-loops (the cursor is their sanctioned home). Pure Rust, no sidecar; gated in
`npm run check` via the `scan:audit` task.

## Self-Format Audit (`format:audit`)

```bash
npm run format:audit     # `tsv format --check .` over the repo
```

**What it proves.** Two things at once, and it fails on either:

- **exit 1 — a would-change file**: the committed tree is not a `tsv format` fixed
  point. Because the tree is committed formatted, this also makes the audit an
  **idempotency** check on real code: a non-idempotent file can never be committed
  clean, so it shows up here rather than as silent churn.
- **exit 2 — a parse error**: tsv rejects a file it must be able to read. This is
  the signal with no other home — every over-rejection the repo's own TS has hit
  was found here first.

**Why it is not redundant with the corpus gates.** `corpus:compare:format` and the
conformance gates read **other** repositories (the `../corpora` snapshot, prettier
suites, the live working trees). None of them read tsv's own `benches/js`, `scripts`,
or `crates/**/npm` sources, so nothing else covers this tree.

**Scope.** The root `.formatignore` prunes all four fixture trees (`tests/fixtures/`,
`tests/fixtures_compile/`, `tests/fixtures_strip/`, `tests/fixtures_imports/`) — those files are DATA whose whole claim is the state
they are committed in, and many are deliberately not format fixed points. A
directory argument can never step past that, and neither can a named file: one under an
excluded path is skipped with a warning, so the rule guards the fixtures from an explicit
`tsv format <file>` as well as from a directory run.
Markdown and JSON are out of scope entirely — they stay hand-maintained.

**Blind spots.** It only sees shapes this repo's own source happens to contain, so
it is a dogfooding tripwire, not a survey — a formatter bug in a construct tsv's
own TS never writes stays invisible here. The injection audits (`gaps:audit`,
`blanks:audit`) and the corpus gates are the discovery arms.

**Build world.** Runs the `tsv` binary of the shared `--profile corpus` world, which
`npm run build:check` builds — `tsv_cli` and `tsv_debug` selected in ONE cargo
invocation, so it adds no separate compile. This leg wants the `tsv` BINARY, which the
audits' own `-p tsv_debug --features _internal_audits` selection builds only as a library; a
`-p tsv_cli` selection of its own resolves features without `_internal_audits` and so compiles the
whole stack a second time in the same profile (most of a stack rebuild, on every
edit). Reintroducing `cargo run -p tsv_cli` here silently restores that second world — the
claim holds only while this leg and `discovery:audit` go through `build:check`.

## Corpus Discovery Parity Audit (`discovery:audit`)

```bash
npm run discovery:audit
```

**What it proves.** The real-code corpus every gate and bench reads is DEFINED by the
`../corpora` snapshot's committed tree — its materializer lists tracked files at the
pinned upstream commits — and never by tsv's own discovery, so a tsv discovery bug
cannot silently shrink every consumer's corpus. This leg makes that separation
observable: it runs the production discovery (`tsv format --list ../corpora/collections`
— `tsv_cli`'s walk, ignore-file and safety-net handling included) and compares the
result with `git ls-files` over the same tree filtered to the extensions tsv formats
(`.ts`/`.mts`/`.cts`/`.js`/`.mjs`/`.cjs`/`.svelte`/`.css`). The two lists must be
identical. A snapshot file tsv does not list is a **discovery finding** — a prune firing
on real code (a directory name a safety net or the build-output heuristic claims), or an
extension tsv stopped formatting. A listed file the snapshot does not hold is a
**bookkeeping finding** — an extension tsv formats that the probe's list does not name
(update `TSV_EXTENSIONS` in `scripts/discovery_audit.ts`), or an untracked file. The
extension list is restated in the script on purpose: read from the Rust side, the probe
would agree with tsv by construction.

**Blind spots.** It grades the snapshot only, so a prune that fires on a directory shape
no collection contains stays unseen until a collection carries it — the corpus growing
is what widens this audit. It says nothing about what tsv does WITH a file (the corpus
gates own that); only that discovery reaches it.

**Gating.** In `npm run check` beside `roundtrip:audit:prettier`, with the same
opportunistic posture: `../corpora` present ⇒ it gates, absent ⇒ a loud `NOT RUN` line
and exit 0 (the CI `check` job has no sibling checkouts). A checkout that is present without
the snapshot's `collections/` is a broken one, not a machine without one: it says so and exits 1. An invariant, not a count pin,
so a smaller corpus can only cost coverage. A **dirty** checkout is refused rather than
graded — `git ls-files` describes the commit, the walk describes the disk, and a local
modification would otherwise read as a tsv finding (`npm run doctor` reports the same
state). ~0.1 s on the `--profile corpus` `tsv` binary of the shared build world (`npm run
build:check`), which `format:audit` has already built.

## Engine Parity Audit (`engines:audit`)

```bash
npm run engines:audit -- [roots...]  # --json
```

**What it proves.** tsv's formatter is one Rust source compiled twice — to wasm32 for
the npm packages, natively for `tsv_cli` and the N-API addon — and the packages state
the equality as a contract. Nothing graded it: the fixture gate runs the native build
alone, and the package suites run a few inputs per package,
which proves each bundle *runs*, not that it *agrees*. This copies each corpus root into
two temp trees, formats one with the native CLI and the other with the WASM CLI, and
requires the two runs to agree on everything observable: exit code, the changed-path
list on stdout, the diagnostics on stderr, and every resulting byte on disk. Both bins
run with the temp tree as cwd, so even the paths they print are comparable. A run a
signal ended (an abort, a fault, an OOM kill) is a finding whatever the other side did, so
two engines killed alike never read as agreeing. The default
roots are `tests/fixtures` and `tests/fixtures_compile` plus `../corpora/collections`
when the snapshot is present — the `input_invalid_*` family among them, so a refusal has to be worded alike as much as a format.

Two trees rather than one tree twice, deliberately: formatting with native and then
re-running WASM over the SAME tree would prove only that native's output is a WASM fixed
point, which two engines with genuinely different outputs can both satisfy.

**The strip leg.** The type strip ([strip.md](./strip.md)) prints rather than writes, so it is
graded per file: over every input in the strip's extensions under `tests/fixtures_strip` and
`tests/fixtures`, `tsv strip <file>` runs on both bins (cwd the repo root) and their exit
code, stdout and stderr must match. The `../corpora` snapshot is too many files to spawn
twice each, so there one Node child imports the staged native `@fuzdev/tsv` loader and the
wasm package side by side and requires `strip_typescript` to return the same result for
every file — the code, or every field of a refusal or a parse error. That half takes the JS
family's files too (`.js`/`.mjs`/`.cjs`, which `tsv strip` refuses), since the API reads any
source as TypeScript. It grades the engines alone (the drivers' strip contract is
`scripts/test_napi_npm.ts`'s parity rows), and needs the native loader staged, not just the
CLI binary.

**The imports leg.** The import records have no CLI, so they ride the same in-process child:
over `tests/fixtures_imports` and the snapshot, `parse_imports_typescript` for every file in
the strip's engine extensions (a JS file with `dialect: 'js'`, as `tsv` reads one) and
`parse_imports_svelte` for every `.svelte` file must return the same result on both engines
— the records, or every field of a parse error.

**The parse leg.** The parse wire rides the same child, from each package's `./parse` entry:
over `tests/fixtures` and the snapshot, `parse_<lang>` (by extension — `.svelte`, `.css`,
and the strip's engine extensions for TypeScript, a JS file with `dialect: 'js'`) must
return the same result on both engines, compared by the two trees' serializations, so key
order counts. That a decoded tree is the JSON wire's is the tape gates' to grade
([tape_format.md](./tape_format.md)), and the package suites' over the native CLI's wire.

The WASM side runs under **node**, the host `cli.js` ships for, not under Deno's compat
layer — which is not a detail: some `cli.js` bugs exist only on that host. Spawning the
worker pool pipes the workers' stdio through the parent and flips fd 1 to non-blocking, so a
synchronous `writeFileSync(1, …)` can throw `EAGAIN` into a full pipe and kill the run — with
files already rewritten and the report of what changed lost — which Deno's layer would never
show.

**Blind spots.** It compares the two CLI **drivers** as well as the two engines, so a
driver-only difference reads as a failure here (a real finding, just a differently
located one — `scripts/test_napi_npm.ts` is where the driver contract is pinned flag by
flag). It sees only inputs the corpus holds. And a divergence both engines share, from prettier, is the
conformance gates' business, not this one.

**Gating.** CI's `artifacts` job, after the N-API steps — the first point at
which both artifacts exist (`build:packages` made the wasm one, the N-API step's
`cargo build -p tsv_cli --release` the native one). Deliberately **not** in `npm run check`,
which builds no packages — nor on the publish path: `scripts/publish.ts` runs
`validate:artifacts`, the wasm package suites (`scripts/test_npm.ts` per package),
`test:depth:wasm`, `test:bun` (the wasm packages under Bun) and `typecheck:packages`, which grade each bundle alone, so the one engine-agreement verdict a
release gets is the CI run on the commit it ships. Locally:
`npm run build:npm:all -- && npm run build:napi:packages` first. Both bins, the native loader and its addon are mtime-guarded like every other staged artifact,
so a run against a binary from before a formatter change refuses rather than reporting a stale
agreement. `../corpora` absent is a warn-skip (CI has no sibling checkouts); every root
skipping is a failure, since then nothing was compared. It takes a few seconds.

## Doc-Link Audit (`docs:audit`)

```bash
# rustdoc over the whole workspace with the doc lints denied. No artifact is
# consumed — the run itself is the assertion.
npm run docs:audit
```

**What it proves.** That every `[`path`]` in a doc comment still names something that
exists. A doc link is the only claim a doc comment makes that a machine can check, so an
unresolvable one is a **stale doc**, not a formatting nit. Every occurrence found when this
gate was introduced was a rename that left back-references behind: a struct field doc'd as
mirroring `ElementContext::block_flow_multiline`, a field that never existed on that struct
(the value is a local, cached for two readers); `stripped_redundant_paren_leading_line_comments`,
renamed to `stripped_redundant_paren_member_leading_run`, still named by two callers — one of
which also mis-described how the two forms differ; and `ControlFlowGap::BlockToKeyword`, an
enum that exists nowhere, for `push_block_to_keyword_gap` twenty lines below. None was
reachable by any other gate; they surfaced only once the accumulated broken links were
cleared — the argument for denying rather than warning: a pile of known-broken links is
precisely what hides the next one.

**Why `--document-private-items`.** All three staleness findings above were on **private**
items, which a default `cargo doc` never checks. This codebase puts its design rationale
on private functions, so the private-items build is both the one maintainers read and the
only one where the gate has teeth.

**Why the whole crate has to reach it — three silent coverage holes**, all failing the same
way, which is the thing to remember about this gate: **absent code is indistinguishable from
clean code**, so its coverage is a claim about what got compiled, not about what is in the tree.

- **A bin target whose name collides with its lib's is skipped outright** — `cargo doc`
  documents a crate's *targets*. `tsv_debug` has exactly that shape —
  a `[[bin]] name = "tsv_debug"` beside a lib of the same name — so with `audit/` and `cli/` declared only in
  `main.rs` (two trees that are most of the crate) the gate would grade only the rest and
  report green, a deliberately broken link in either passing. The crate is therefore one lib,
  with `main.rs` a shim over `cli`, which also keeps the shared modules from compiling twice
  under two roots.
- **`#[cfg(feature)]`** — several `audit` submodules sit behind `_internal_comment_check`, so a
  default-feature build cannot resolve a link that names them; hence `--all-features`, which
  reaches gated code in every crate, not only this one. The converse — a link that resolves
  only with a feature on, in a crate docs.rs builds with it off — is
  [`docs:audit:docsrs`](#docsrs-build-audit-docsauditdocsrs)'s.
- **`#[cfg(test)]`** — rustdoc does not document test items under any feature set, so **every
  doc link inside a `#[cfg(test)] mod tests` is ungated** — including the ones on test-only
  `static`s and helpers, which is where a codebase like this one parks its oracles. A rename
  that leaves a back-reference in a test module's docs is invisible here and is caught only by
  reading the diff (as in `tsv_ts::lexer::token`, where the `KEYWORDS` oracle's doc still named
  a `const` that a perf change had replaced).

⚠️ **A link in a module's `//!` docs resolves in the parent module's scope, not the module's own.**
A `super::` path in an inner-doc block therefore means one level higher than the same path written
in a `///` beside it, and a name a `use` brought into the module is not in scope. Write those as
absolute `crate::` paths. A private item of a *sibling* module is nameable by no path at all — drop
the link and leave plain backticks.

**Lints, and one deliberate exemption.** `broken_intra_doc_links` (the staleness detector),
plus three mechanical ones that keep it legible — `invalid_html_tags` (prose like
`<script>` or `Vec<Doc>` that rustdoc reads as markup), `bare_urls`, and
`redundant_explicit_links`. `private_intra_doc_links` is **allowed on purpose**: public
docs here routinely link private items, and under `--document-private-items` those links
resolve and navigate, so satisfying that lint would replace working navigation with inert
backticks in exactly the build that matters.

**Where the lints live.** `[workspace.lints.rustdoc]` in the root `Cargo.toml` carries them
for day-to-day work (IDE, a bare `cargo doc`) along with the rationale. The task re-states
them as `RUSTDOCFLAGS` because `tsv_ffi` and `tsv_napi` define their own `[lints.clippy]`
tables, which Cargo cannot merge with `[lints] workspace = true` — so they do not inherit,
and only the task's flags cover every workspace crate. It runs under `env -u
CARGO_ENCODED_RUSTDOCFLAGS`, since cargo reads that variable ahead of `RUSTDOCFLAGS`, even set
empty, and a caller's would drop every one of them.

**Blind spots.** It checks that a link *resolves*, never that the surrounding prose is
true. A doc that describes behavior the code no longer has passes cleanly; so does a
correct link attached to a wrong claim. Two of the three findings above came with prose
errors *beside* the dead link, and those needed reading, not the gate.

**Build world.** `cargo doc` builds its own rmeta; it does not share the `--profile corpus`
world the other `check` audits use, so it adds a short compile of its own.

## docs.rs Build Audit (`docs:audit:docsrs`)

```bash
# one `cargo doc -p <crate> --no-deps` per crate with a [package.metadata.docs.rs] table,
# at that table's features, plus one at its defaults where the two differ
# (scripts/docsrs_audit.ts)
npm run docs:audit:docsrs
```

**What it proves.** That every crate meant for docs.rs builds its docs the way docs.rs
will: alone, at its own feature set, with `[workspace.lints.rustdoc]` copied into the
package (so `broken_intra_doc_links` is denied there too). A link to an item behind a
feature that set leaves off — a link to `Wire::Loc` under `locations`, or to a module under
`json` — fails the crate's whole docs.rs page, and `docs:audit` cannot see it: its
`--all-features` build turns every gate on, and a `--workspace` build unifies features
across crates, so the link resolves through some other crate's features. Here each crate
is built on its own.

**Which crates, at which features.** A crate is graded when its `Cargo.toml` carries a
`[package.metadata.docs.rs]` table, which marks it as meant for docs.rs and is the one
place its docs.rs feature set is written; the script reads `features`, `all-features` and
`no-default-features` from it rather than restating them (`scripts/docsrs_crates.ts`, the
reader `deps:audit` shares). That reader is a closed classification: every workspace
member, the root test package included, carries the table or says `publish = false`, never
both and never neither, and the gate fails naming a member that breaks it — so the graded
set is exactly what `cargo publish --workspace` publishes (it skips the `publish = false`
members), and a new crate cannot reach crates.io ungraded. No table anywhere is a failure,
not a pass.

**The default-features leg.** A crate whose table names a feature set other than its
defaults (today the three language crates, documented with `locations`) is built a second
time at its defaults — the page a consumer's own `cargo doc` renders after `cargo add`, and
where a link written against the docs.rs features breaks: an always-on page linking an item
behind `locations` resolves in the docs.rs build and fails this one. A crate docs.rs
documents at its defaults is built once.

**Lints.** The `docs:audit` set, plus `--cfg docsrs` as docs.rs passes it, with two levels
changed: `private_intra_doc_links` is **denied** rather than allowed — docs.rs documents
public items only, so such a link is inert on the published page — and so is
`unfulfilled_lint_expectations`. The lint cannot tell a hidden item from a rendered one, and
the hidden internals link private items on purpose (`docs:audit` navigates them under
`--document-private-items`), so each hidden module or item whose docs do carries
`#[expect(rustdoc::private_intra_doc_links)]`. The lint fires only in this public-only build,
so this is the one build that sees such an expectation go stale, and a stale one fails it.

**Rendered links.** A link to a `#[doc(hidden)]` item resolves, so no
lint fires, yet the item is not on the page: a hidden **member** (method, field, variant)
renders an `<a>` whose `#anchor` its page lacks, and a hidden **page** item (fn, struct,
module) renders as inert bracketed code, `[<code>name</code>]`, with no `<a>` at all. So once
every build has run, the script reads each crate's render back: every relative href into a
graded crate's pages must name a page that exists and, with a fragment, an `id` that page
carries (compared raw — rustdoc percent-encodes ids and hrefs alike), and every inert
bracketed code span is counted. Each `cargo doc -p <crate> --no-deps` writes only that crate's
directory and a crate's docs.rs leg runs **last** (the defaults leg first), so by then every
crate's docs.rs render is on disk, and a cross-crate href is checked against its sibling's.
The crates build in the root `Cargo.toml`'s `members` order, which lists each crate after its
dependencies — and must: rustdoc renders a link into a dependency only when that dependency's
render directory already exists, so a crate documented ahead of one it links would render the
link inert and fail the gate. A render with no `index.html` **fails** the gate,
since an empty read-back would otherwise report no dead renders. Links into std,
external crates, source pages and rustdoc's own files are not graded. A dead render —
dead anchor, dead page or inert span — **fails** the gate, each one listed when a crate
has few (or with `-v`).

**Stale pages.** rustdoc never deletes a page it no longer writes, so a page an earlier run
left — an item since hidden, renamed or removed — would make an href into it read as alive.
The script removes each crate's render directory (`target/docsrs/doc/<crate>`) before each
of that crate's builds, so the read-back sees only what this run wrote: every graded crate
is rebuilt on every run, and a failed build fails the gate before the read-back.

**Blind spots.** A hidden link written without backticks (`[name]`) renders as plain
bracketed text, indistinguishable from prose, so the rendered-link pass cannot count it,
and no lint fires for a hidden target (a private one is the lint's). A hidden module's own
`#[expect]` covers every link in it, so a hidden module made public again keeps silencing
its private links until the expectation is removed. It builds the host target only, whatever the table's `targets` say, and
with the pinned stable rustdoc, where docs.rs runs a nightly one, so a lint only nightly
fires (or a level nightly changed) goes unseen. `cargo doc -p tsv_cli` also documents the
`tsv` binary, which docs.rs does not, so for that crate the leg is slightly stricter than
docs.rs. A publishable crate whose table is spelled inline (which the script's reader does
not parse) reads as untabled and fails the classification rather than passing ungraded, and
a `publish = false` the reader cannot see — not a bare line of its own, or after a `[` anywhere
in the `[package]` table (a `keywords = [...]` above it) — reads as publishable the same way. It grades a crate's docs.rs feature set and its defaults, not
every other feature combination a consumer might pick (`docs:audit`'s `--all-features` covers the
union, nothing covers the subsets between). Like `docs:audit`, it checks that a link
resolves, never that the prose is true.

**Build world.** Its own target directory, `target/docsrs`, since its lint flags differ
from `docs:audit`'s and a shared `target/doc` would make the two rebuild each other's
output on every run. The flags go to cargo as `CARGO_ENCODED_RUSTDOCFLAGS` as well as
`RUSTDOCFLAGS` (`scripts/roots/docsrs_audit.ts`): cargo reads the encoded one first, and the
`CARGO_*` the script passes through would otherwise let a caller's replace them.

## Published-Graph Dependency Audit (`deps:audit`)

```bash
# one `cargo tree -p <crate> -e normal,build --all-features --target all` per crate with a
# [package.metadata.docs.rs] table; fails on a denied package (scripts/deps_audit.ts)
npm run deps:audit
```

**What it proves.** That no crate meant for publishing reaches a denied package through a
normal or build dependency, so a consumer of a published tsv crate never builds one because
of tsv. The denied list is the workspace dependencies whose entry carries features that
would unify into a consumer's own copy and change its behavior — today `serde_json`, whose
`preserve_order` + `float_roundtrip` + `arbitrary_precision` change how a consumer's
`serde_json` deserializes (an internally tagged enum holding an `f64` stops deserializing,
`1.0` and `1.00` compare unequal, key order changes). The fixture gate needs those features
(`tsv_debug`), so the entry keeps them, and this audit keeps `serde_json` to
dev-dependencies (`tsv_lang`'s writer oracle, `tsv_html`'s entity-table generator, the
`tsv_svelte` / `tsv_napi` tests) and to crates nothing publishes (`tsv_ffi`, `tsv_debug`,
the root test package). The wire writer formats its `f64` with `zmij`, the formatter
`serde_json` calls, graded byte-for-byte against `serde_json` by `f64_matches_serde_json`.

**Which crates, how.** The crates with a `[package.metadata.docs.rs]` table — the one
definition `docs:audit:docsrs` shares (`scripts/docsrs_crates.ts`). Features are additive,
so `--all-features` reaches every package any feature subset can, and `--target all` keeps
target-specific dependencies in. A denied package fails the crate, and the inverted tree
(`-i`) prints the path to it. A crate whose listing does not name the crate itself fails
too, so an empty listing never reads as a pass.

**Blind spots.** Only the listed packages are denied: a new workspace dependency with
consumer-visible features is not graded until it joins the list. A publishable crate
without the docs.rs table fails the shared classification (`docs:audit:docsrs`) rather than
going ungraded. It grades the graph `Cargo.lock` resolves; a denied package is reached by an edge
tsv declares, which no consumer's resolution removes, so the lockfile cannot hide one.

## Package Contents Audit (`package:audit`)

```bash
# one `cargo package --list -p <crate> --allow-dirty` per crate with a
# [package.metadata.docs.rs] table, plus one `cargo metadata --no-deps`; no build
# (scripts/package_audit.ts)
npm run package:audit
```

**What it proves.** That each crate meant for publishing uploads what a crates.io consumer
should get, and states what it should. From the file list `cargo publish` would upload: a
`README.md` and a `LICENSE` ship, the `LICENSE` holds the root `LICENSE`'s bytes (each crate
commits a symlink to it, which cargo packages as a regular file), every `NOTICE` in the crate
directory ships and `tsv_html` must hold one (the WHATWG entity table it carries is attributed
there), `tsv_html`'s `src/entities.json` does not ship (the generator's input stays in the
repository; the crate carries only the table generated from it), no other Markdown ships (`CLAUDE.md` is excluded per crate; a stray doc fails), and the
listing names `src/lib.rs`, so an empty listing never reads as a pass. Every link in the
README is absolute, since crates.io renders it away from the repository. From the resolved
manifests: each crate's `rust-version` is the major.minor of the channel `rust-toolchain.toml`
pins (the MSRV a consumer reads is the toolchain CI tests), its license is `0BSD` (`tsv_html`'s
`0BSD AND BSD-3-Clause`, for the WHATWG table it compiles in), and the
readme cargo resolved is `README.md`. A crate that ships a binary (`tsv_cli`) carries a
`[package.metadata.binstall]` table that `cargo binstall` can resolve to the version's GitHub
Release: a bare-binary format, the third-party quick-install source disabled, and one override
per Rust target whose URL names exactly the asset the release workflow uploads for that
target's triple — the triples read from `.github/workflows/release.yml`'s build matrix, the
asset spelled by `release_asset_name` (`scripts/napi_host.ts`, the function
`scripts/release_assets.ts` names the assets with), the dynamically-linked musl triple
deliberately unmapped (`scripts/release/binstall.ts`; unit-tested in `test:node`). A crate
with no binary carries no such table.

**Which crates.** The members with a `[package.metadata.docs.rs]` table
(`scripts/docsrs_crates.ts`, the reader `deps:audit` and `docs:audit:docsrs` share). The same
`cargo metadata` read cross-checks that reader: the members cargo would publish (`publish`
unset) must be exactly the crates it lists, so a `publish = false` its regex cannot see fails
here instead of grading a crate nothing publishes.

**Blind spots.** It reads the listing, not a built `.crate`, and never compiles the packaged
sources — `cargo publish --workspace --dry-run --locked` does both
([`publish:crates`](#crates-publish-rehearsal-publishcrates), which needs the network, so it
gates in CI rather than in `check`). A symlinked `LICENSE` that a checkout without symlink support turns into a text file fails
the content compare on that machine only. It grades that a README exists and links absolutely,
never what it says. The binstall leg grades the URL templates against the workflow's
matrix, never against a published Release (that needs the network: run `cargo binstall
--dry-run tsv_cli` against a real release to see it resolve). `--allow-dirty` lists the working tree as it stands, untracked files
included, so a run on a dirty tree grades what a publish from that tree would upload.

## Crates Publish Rehearsal (`publish:crates`)

```bash
npm run publish:crates              # dry run: crates.io API read, semver-checks, cargo publish --dry-run
npm run publish:crates -- --bump minor  # also grade an already-live version as the next minor
npm run publish:crates:package      # the packaging half alone (semver-checks and the API read skipped, said so)
```

**What it proves.** That each crate meant for publishing (`scripts/docsrs_crates.ts`, checked
against cargo's own reading of `publish`) packages and **builds alone from its tarball**, in
dependency order, against its siblings' tarballs through cargo's local overlay registry —
`cargo publish --workspace --dry-run --locked`, the build no workspace command reaches, since
there features unify across members. With the public-API gate on (`publish:crates`), each
crate's public API is graded by `cargo semver-checks` at the crate's docs.rs feature set named
explicitly, against its **published** baseline on crates.io (the highest release below the
version, so a release is graded at the level the version change states; an already-live
version only at a `--bump <level>`). The feature set is named rather than left to the tool's
own heuristic (every feature but a few name patterns), so the graded surface is exactly what
docs.rs renders.

**Blind spots.** A crate with **no published release has no baseline**: the gate SKIPS it,
per crate and again in the run's summary, and grades nothing — so until the first publish it
proves nothing about the public API, and an already-live version without `--bump` (every run
between releases) skips the same way. There is no committed API snapshot. It needs the
network (the crates.io API, whose failed lookup fails the run, and the index), so it is not in
`check`; `publish:crates:package` reads no API, only the index. At an unchanged version cargo
reuses an earlier run's `package/` under the target directory and its overlay unpacks under
the cargo home, which would verify an earlier tree's sources; the script removes both first
— the target directory as `cargo metadata` reports it, so `CARGO_TARGET_DIR` and
`build.target-dir` are honored — along with any overlay directory the removal empties
(non-recursively). The script is granted writes beneath `target/package` and
`$HOME/.cargo/registry/src` alone, so a target directory or cargo home anywhere else FAILS the
run, naming the variable that moved it, rather than going uncleared. The packaging build is cargo's default `dev` profile, not a
shipped one.

**The real publish** (`publish:crates:ci --wetrun`, in the release workflow alone) refuses a checkout that is not the release:
HEAD must be the commit `v<version>` names (a missing local tag refuses too) and the tree
clean, untracked files included — crates published from any other commit would carry, under
the released version and for good, source the release never had.

## Wire-Type Drift Check (`check:ast-types`)

```bash
npm run check:ast-types     # scripts/check_ast_types.ts
```

Three arms (below) over `crates/tsv_wasm/types/tsv_ast.d.ts` and the AST schema table it is generated
from (`tsv_ast_schema.json` beside it; `npm run check:ast-schema` holds the two together); A and C share one generated file
and one `tsc -p tsconfig.ast_types.json` (strict, no ambient types: the generated file and the
`.d.ts` it imports). ~17 s a run (nearly all arm C), changed or not: `tsc` keeps no cache.

**What it proves.** That `crates/tsv_wasm/types/tsv_ast.d.ts` still describes what the
converter emits. That `.d.ts` is generated from the table and it **ships** — `@fuzdev/tsv-parse-wasm`
bundles it, so it is the wire contract consumers type against. [`schema:audit`](#schema-audit-schemaaudit)
holds the table's keys, order and presence to the writers; what it cannot hold is a member TYPE
the table spells (a union missing an alternative, a literal too narrow), which only a compiler
typing real wire against the `.d.ts` sees. TypeScript's excess-property checking on the generated object literals catches
both directions of drift: a field the converter emits that the `.d.ts` lacks ("may only specify
known properties"), and a field the `.d.ts` requires that the converter does not emit
("Property 'X' is missing"). Renames and value-type changes fall out the same way.

**Three arms, because "does it drift" and "is anything ungraded" are different questions.**

- **A — writer conformance.** The curated `tsv parse --locations` samples — the only arm that
  types `loc` / `name_loc`, since the fixture wire is span-only. Grades the LIVE writer, so it
  is the arm that fails the moment a `write_*` changes.
- **B — wire-type coverage.** Every `type` discriminant present in the committed fixture wire
  must name a table entry the `.d.ts` declares, or a spelling a `data` field's
  `discriminators` name: a prop's `type` (`String`, `Number`, `Boolean`, `Array`, `Object`),
  a DATA key inside the evaluated `<svelte:options customElement>` props config, no node at
  all. Read where the walk meets each
  object, CSS-keyed as the table keys its CSS entries — no type-checking, and the widest reach of
  the three. A stale `discriminators` name also fails, so the table cannot quietly outlive its
  reason.
- **C — fixture-corpus conformance.** Arm A over inputs nobody curated: a computed minimal cover
  of the corpus's `expected*.json`, typed against the same `.d.ts`. Stronger than arm A in two
  ways, not merely wider — the committed `expected.json` is the CANONICAL parser's output with
  `loc`/`name_loc` stripped (`fixtures_update_parsed` regenerates it), so this arm grades the `.d.ts` against the ORACLE
  rather than against tsv's own opinion; and its inputs are the whole tree.
  `expected_ours.json` wins where a fixture declares a parser divergence.

⚠️ **The cover's target is the field SLOT — `ParentType.key -> ChildType` — and getting that
unit right is the whole design of arm C.** Excess-property *and* value-type checking fire per
(interface, key, value shape), so a cover is exactly as strong as the unit it spans. This was
wrong twice, both times caught by canarying against a known-real bug rather than by reasoning:

| cover unit | files | found | missed |
| --- | --- | --- | --- |
| node **type** | 99 | — | a wrong `TSInterfaceDeclaration.extends` (the node was reached via a class `implements` clause, the position never) |
| **position** (`Parent.key`) | 267 | that one | a loc-less `TSTypeAnnotation` on block bindings, two attachment hosts, a `TSExpressionWithTypeArguments.expression` that is a `TSQualifiedName` — each a position already covered by some *other* value shape |
| **slot** (`Parent.key->Child`) | 770 | all of them | — |

The cost was measured before choosing: ~1 s for positions against ~19 s for slots, on a `check`
whose total is minutes and whose cost is dominated by build configuration rather than audit
code. Two things keep the price honest. Slots inside a `data` field's value (parent or child
among the table's `discriminators` names) are excluded from the cover target — they type
against the data's own type, not a node's, so covering them graded nothing. The checker keeps no
cache, so each run pays the full price, the cover's size being what bounds it. Reverting is a one-line change in
`wire_field_slots`; the trade it buys is precisely the class of bug this gate exists for. Same
lesson one level up from the one that motivated arm B, and then again one level up from that.

**Arm C composes with `fixtures_tests`, and that is where its reach over *tsv* comes from.**
Arm C never runs tsv's parser — it types the **committed** `expected*.json`. What makes that a
statement about tsv is the other gate: `cargo test --test fixtures_tests` holds tsv's parse
equal to `expected.json` for every fixture. Compose the two and every field position tsv emits
over the corpus is typed, with neither gate doing both jobs. Two consequences worth stating
because they are easy to forget in either direction: arm C **cannot catch a parser bug** (that
is `fixtures_tests`' remit, and a parser regression leaves arm C perfectly green), and the
composition is only as strong as its weaker link — a narrowed `fixtures_tests`, or an
`expected.json` gone stale against the live oracle, breaks the conclusion about *tsv* while arm
C keeps reporting truthfully about the `.d.ts`. That freshness is `fixtures_tests`' own
(P1 against the live canonical parser, in `check`).

**Blind spots.**

- **A position under an `unknown`-typed field is not graded** — arm B covers only the *names*
  under it. Only one such field remains, and its shape is the point: one single node
  (`<svelte:options customElement>`).
  Everything else is typed. Widening one is how a region gets *behind* the gate rather than
  merely inside it — typing `Script.content` (`unknown` → `Program`) is what put the `<script>`
  side of every `.svelte` fixture under arm C at all, and typing the CSS tree below the
  stylesheet roots is what put every `<style>` and `.css` fixture there.
- **It asks only whether the two sides AGREE on a shape arm A reaches** — never whether that
  shape is the one acorn / `parseCss` / Svelte actually produce. Arm C narrows this a long way
  by grading the committed oracle wire, but the parse conformance gates remain the authority.
- **Arm B is a NAME check** — CSS-keyed, so the JS comment `Block` does not cover the CSS
  `Block` node's name, but blind to position: a DATA key spelled `"type"` reads as a
  discriminant (`Boolean`, the `customElement` config entry above), which is why the table
  names it on the field holding it. Arm C is what walks the typed paths, and `schema:audit` is
  what resolves every object to an entry by position.

The table and its checklist in
[crates/tsv_wasm/CLAUDE.md §TS Type Maintenance](../crates/tsv_wasm/CLAUDE.md#ts-type-maintenance)
are what carry a writer change; this gate and `schema:audit` are the backstops.

## Loc Cross-Grade (`check:loc`)

```bash
npm run check:loc         # builds target/corpus/tsv_debug, then scripts/check_loc.ts over tests/fixtures
```

**What it proves.** That tsv's two implementations of its one `loc` definition agree: the
Rust writers' loc wire and the shipped `crates/tsv_wasm/npm/locations.js` reconstruction of
the span-only wire of the same parse deep-equal each other (key order ignored — the writer
places `loc` after `end`, the reconstruction appends it) on every document of the fixture
tree, in all three languages. The definition — every object with numeric `start`/`end` gets
the line and UTF-16 column of those offsets, one line-terminator rule per document — is
stated in [architecture.md §`loc` lines](./architecture.md#loc-lines-one-rule-per-document) and in `locations.js`'s module doc; Svelte's departures from it are cataloged in [conformance_svelte.md](./conformance_svelte.md#svelte-template-corrections-corpus-enforced).

**Why it exists.** The fixtures pin the **span-only** wire (`expected*.json` is the
canonical output with `loc` and `name_loc` stripped), so `fixtures_tests` grades no `loc` at
all; without this leg, `npm run check` would not see a writer and the shipped helper
drifting apart. Neither side carries a hand-written expectation — each is the other's
drift check.

**How.** One `tsv_debug loc_wires` process (`cli/commands/loc_wires.rs`) parses every
parseable source file in each fixture directory at its `goal` marker's goal — the
`input.*` and its format variants, since `loc` needs no oracle (a lone leading BOM among
them) — and streams both wires and the exact source as NDJSON; `scripts/check_loc.ts`
reconstructs each span-only wire and compares (`benches/js/lib/loc_cross_grade.ts`, shared
with the corpus comparator). No sidecar, no `node_modules`.

A document the fixture tree
requires tsv to parse — the input and every variant tsv's own formatter reads
(`unformatted_*`, `unformatted_ours_*`, `prettier_variant_*`, `variant_*`,
`divergent_variant_*`) — fails the run if it does not parse. A prettier-side form
(`output_prettier.*`, `unformatted_prettier_*`, the `prettier_intermediate*_*` kinds), on
which the tree makes no tsv-parse claim, is graded when tsv parses it — prettier's output is
not always valid source — and the ones tsv rejects are a **ledger**,
`scripts/check_loc_rejects.txt`: the exact documents, each one prettier emits that the
validity oracle for the syntax it breaks rejects (Svelte's parser, tsc, the CSS spec — some
of them ones the canonical acorn / Svelte parser accepts, since tsc is the TypeScript oracle
per [CLAUDE.md §Strictness](../CLAUDE.md#strictness-module-strict-script-by-directive)),
the fixture's README saying why.

It is graded both ways: a prettier-side reject the ledger
does not list fails the run (tsv started rejecting a prettier output it parsed, or a new
fixture's prettier output is invalid and needs listing), and a listed document the run walked
that tsv now parses fails as stale (a run over a narrowed root grades the entries under it). Not graded at
all, each by a declaration: `input_invalid_*` (it must fail both parsers) and a
`tsv_rejects.txt` fixture's input. Over the whole tree a language that grades no document fails the run; a narrowed root need only grade something.

**Blind spots.**

- **Not an oracle.** A definition both implementations share and both get wrong passes.
  Inside `check`, the independent grader is `tests/loc_definition.rs`: its own line-start
  scan over every fixture input, sharing nothing with `tsv_lang`'s line table, grades each
  `loc` and `name_loc` against the definition (a `name_loc` also against the name it spans),
  plus the inputs no fixture can hold (a lone `<CR>` / `<LS>` / `<PS>`, a BOM, an astral
  character). The outside reference is the canonical parsers' own `loc`, graded at
  conformance cadence by `corpus:compare:parse`'s loc arm — exactly against acorn for
  TypeScript, and against Svelte through its cataloged tolerance rows
  (`benches/js/lib/loc_tolerance.ts`), over the `gates` corpus and, with `--fixtures`, over
  each fixture's parse-pinned documents (the input and its `expected_<stem>.json` variants,
  the ones an oracle verdict is committed for). That arm runs this cross-grade first, so a
  tolerance row can only ever excuse the oracle.
- **The fixture tree's inputs are format fixed points**, so no input holds a raw `<CR>`; the
  lone-`<CR>` rule is graded by the injection variants of `wire:audit:terminators` (whose
  comparator runs the same check) and by the package tests in `scripts/test_npm.ts`.

## Tape Gate (`check:tape`)

```bash
npm run check:tape          # builds target/corpus/tsv_debug, then scripts/check_tape.ts over tests/fixtures
npm run tape-shapes:update  # rewrite the fast-shape list from the fixture wire, then regenerate
```

**What it proves.** That the tape ([tape_format.md](./tape_format.md)) carries every fixture
document's span-only wire exactly, and that its two canonical encoders agree. Per document — each
parseable input and format variant, the documents `check:loc` grades — the offline encoder
(`scripts/tape_encode.ts`) writes the wire's tree to a tape byte-equal to the Rust
transcoder's (`tsv_debug::transcoder::Transcoder`, the oracle); the shipped decoder
(`crates/tsv_wasm/npm/tape_decode.js`) reads it back to a tree deep-equal to `JSON.parse`'s,
key order and `-0` included; so does its iterative interpreter alone, the path a stack
overflow falls back to; and so does the decoder over the same wire written with every typed
record entry-generic, so every entry's descriptors are read by the interpreter that serves the
masks no fast shape covers. "Deep-equal" makes one narrow exception, the decoder's two JS values
(tape_format.md §The JS values JSON cannot hold): a regex or BigInt literal's `value`, a `RegExp`
or `bigint` where the wire holds `{}` or digits, is graded against acorn's own value for that
literal, re-derived from the wire node's `regex` / `raw` (`decoded_difference`,
`benches/js/lib/js_values.ts`), and everything else exactly. It also refuses a committed decoder
generated from another table or shape list. For every document it grades the **direct** tape as well — the one its
wire writer writes itself, its refs true offsets (tape_format.md §A direct writer), the producer
every binding ships: the Rust half holds its words to its bytes and it to the wire (it prints
back byte for byte, and the transcoder canonicalizes that printback to the transcoded tape — a
failure fails the run), and both decoder paths read it back
to `JSON.parse`'s tree.

**Loc mode** (`{locations: true}`, tape_format.md §Decoding) is graded the same way, against the
same parse's `loc`-bearing wire (`tsv parse --locations`, which the `tsv_debug tape` stream
carries beside the span-only one): every decode above — the fast path through the hot shapes'
twins and the entry-generic loc reader, the interpreter alone, the entry-generic re-encode, and
both paths over the direct tape — run again with the document's language must read back that
wire's tree, key order included (`loc` after `end`, `name_loc` after `name`, Svelte's
`character` positions). It is the one gate holding the decoder's loc mode to the Rust writer;
`check:loc` holds the public reconstruction to it, by deep equality (that module appends its
keys last).
**How.** One `tsv_debug tape` process (`cli/commands/tape.rs`) streams each document's source,
wire and transcoded tape as NDJSON, split on LF alone. It reports the records whose presence
mask is off the fast-shape list; that is no failure (the entry-generic record carries any mask),
and `tape-shapes:update` folds them in. Beside it in `check`, `tests/tape_roundtrip.rs` prints
every transcoded tape back to its wire byte for byte (`tsv_debug::tape::tape_to_json`), and
`tests/depth_limit.rs` transcodes and prints every depth-limit shape on the contract's stack and
grades every writer's direct tape there too; `tests/tape_roundtrip.rs` also grades the
Svelte direct tape over every Svelte document of the fixture tree (its `<script>`s, template
islands — the comment attach included — and `<style>`, written through the TypeScript and CSS
writers' tape copies into the one tape), the CSS one over every `<style>` body of the fixture
tree, read as a stylesheet of its own — the CSS `check:tape` sees standalone is the few `.css`
inputs alone — and the TypeScript one over every `.ts` input at its goal and again at the other
where it parses, over every `<script>` body read as a module of its own, and over expression
islands written under a comment attach outside any Svelte host.

**Blind spots.**

- **The fixtures, not real code**: `tape:corpus` grades the same over the snapshot.
- **The canonical encoders agree on the writers' JSON only.** The offline encoder reads `JSON.parse`'s
  tree, which has lost a number's spelling, a duplicate key and the text order of an
  integer-like key; a wire with any of them still decodes right, but the two tapes may differ.
- **The boundary a tape crosses** (a WASM view, an N-API buffer) is the package suites' and
  `engines:audit`'s to grade, not this gate's.
- **The sink checks nothing here**: the gate runs in the corpus world, assertions off, whose
  sink keeps no frame — a direct tape's header masks and list counts are written as the writer
  states them, unchecked, so this grade (and `tape:corpus`'s) is what sees a wrong one. The
  sink's verifier (each open header against the bits its fields set, each count against the
  items written, each key's entry) is a debug build's: `cargo test`'s `tests/tape_roundtrip.rs`
  and `fuzz:audit:debug`.
- **The direct tape is graded through the writers, not the bindings**: each binding's tape export
  is its language's writer's tape by the bindings' in-crate tests, and what a package hands over
  decodes to the native CLI's wire by the package suites.

## Tape Corpus Leg (`tape:corpus`)

```bash
npm run tape:corpus         # builds the corpus tsv_debug; :run skips the build
```

`check:tape`'s grades over every file of the `gates` view's snapshot tiers in the three
languages (`benches/js/tape_corpus.ts`), tsv's side one `tsv_debug tape --stdin` process: a
panic, a transcoder refusal, a byte difference between the producers, a decoded tree that is not
`JSON.parse`'s (but for the two JS values, graded as §Tape Gate grades them), an empty corpus, a snapshot with uncommitted changes, or a run that graded no file fails it, and so does any parse
error but one: a TypeScript file tsv rejects at the module goal yet parses at the script goal (a
sloppy script) has no wire at the parse's goal and is counted, not graded (its verdict is
`corpus:compare:parse`'s). Every file's direct tape is graded as `check:tape` grades it, a
Rust-side failure answering `direct: …`, and every decode in loc mode too, against the same
parse's `loc`-bearing wire; a run whose direct tapes number fewer than its graded
files of any language fails. No pinned count: it grades a property of every file it reaches —
but one committed list it re-derives: the decoder's hot-shape list (`tsv_tape_hot.json`), cut
from a census of the `own` collections' records, whose cut must hold the committed list's
shapes per language — compared as sets, since the decoder reads the list as one, so a rank
change inside a cut passes and only a shape crossing it fails, named per language
(`npm run tape-hot:update` rewrites the list, then regenerates the decoder). A stale list is
no decoding error, but it would twin shapes the corpus no longer favors, silently. A
`npm run conformance` leg.

## Package-Declaration Check (`typecheck:packages`)

```bash
npm run typecheck:packages                           # every staged package (fails when none is)
npm run typecheck:packages -- format parse all napi  # exactly these, each required (publish.ts)
```

**What it proves.** That the declarations a staged npm package ships compile in a consumer
project as published — the MERGED surface, which no other gate types: `check:ast-types` grades
`tsv_ast.d.ts` alone and the package suites run the JS. `scripts/typecheck_packages.ts` installs
each package (`@fuzdev/tsv-format-wasm`, `-parse-wasm`, `-wasm`, and the napi loader
`@fuzdev/tsv`) into a temp consumer's `node_modules` — its `package.json` plus exactly the
`files` it declares — and compiles lean consumer modules against it through the `exports` map,
every subpath (the root, `./worker`, `./parse`, `./locations`). What they type:

- every facade function's return (`FormatResult` from each formatter, narrowed to a parse
  failure for the two that refuse nothing,
  `ParseResult<Root>` / `<Program>` / `<StyleSheetFile>` from the parsers, each narrowing on
  `ok`) and every option type by name, with a forwarded
  `{sourceType: undefined}` bag on the goalless exports;
- `TsvParseError`'s `kind`, `message`, `frame`, `start`, `end` and `loc` fields, the format
  error's `kind` union, the `IgnoreStack` verdict union, the locator's `position_at` / `loc_of` /
  `reconstruct` and `reconstruct_locations`;
- the WASM lifecycle per condition: under `node`, `init` / `init_sync` / `reinstantiate` and
  `wasm_module` handed to the `./worker` entry's `init_sync`; under `bundler`, the lazy entry
  without `wasm_module`;
- type EQUALITY where an assignment would pass an `any` (`wasm_module` is exactly
  `WebAssembly.Module`, `loc_of` returns exactly `SourceLocation | null`);
- `// @ts-expect-error` negatives for what must not compile — the parse family from a root that formats, a formatter from `./parse`, an unknown option key,
  `sourceType` on a goalless export, a function or option type
  from the other single-family package, `Position` from `./locations`, `wasm_module` from
  `./worker` or the browser entry, the WASM lifecycle from the napi loader. An unused directive
  is itself an error, so the negatives are pinned too.

Every ```ts / ```typescript block of the README the package ships compiles too, each as its
own module, and every ```js / ```javascript block under `checkJs` — so an example must carry
its own imports.

**The matrix.** `strict`, `exactOptionalPropertyTypes`, `noUncheckedIndexedAccess`,
`skipLibCheck: false`, `types: []`; `useUnknownInCatchVariables` off, as a JS reader's catch binding is `any`; `nodenext` resolution (the `node` condition — a wasm
package's `index.d.ts`) and `bundler` (its `browser.d.ts`). The wasm packages grade with the
DOM lib their entries name; the napi loader and every `./locations` subpath grade on `es2022`
alone, which pins that they need none. One program per package and configuration, so one
package's lib reference cannot satisfy another's declarations. A README block that only
compiles under Node (it imports a `node:` builtin or the Node-only `wasm_module`) carries
`<!-- typecheck: node -->` on the line directly above its fence and grades under `nodenext`
with `@types/node`; any other `typecheck:` marker, or one not directly above a graded fence,
fails the run (the grammar is unit-tested in `test:node`). Every `types` target the `exports`
map names must be loaded by some program, so a subpath no consumer module reaches fails rather
than passes ungraded, and a staging missing a file its `files` declares fails naming the file.

**Where it runs.** TypeScript and `@types/node` come from `benches/js/node_modules`; without
them the task fails, pointing at `npm run bench:install`. CI installs no bench `node_modules`, so it
is not in `npm run check`; `scripts/publish.ts` runs it in Step 6 over all four packages —
the three wasm packages it builds, and the napi loader, which it stages for this (a file copy,
no cargo build) although the loader itself publishes from the release workflow. Its preflight
asks for the install. A stale staging is refused as the package suites refuse it
(`scripts/check_staged_freshness.ts`'s shared lists, `BENCH_STALE_OK=1`).

**Blind spots.**

- **One compiler.** It grades with the TypeScript `benches/js` pins; a consumer on another
  major can see diagnostics this run cannot.
- **Lean consumers, not a restatement.** The modules wire the surface; a wrong field type deep
  in the AST declarations is `check:ast-types`'s to catch.
- **A shipped declaration no entry reaches is not graded** — nor can a consumer's compiler reach
  it (the parse-only package ships the generated `tsv_wasm.d.ts`, which no entry imports).

## ASCII Scripts (`test:node`, `validate:artifacts`)

```bash
npm run test:node            # the sources (scripts/ascii_sources_test.ts), in check
npm run validate:artifacts   # the staged wasm packages
```

**What it proves.** Every script an npm package ships (`.js`, `.cjs`, `.mjs`) is ASCII,
comments included. V8 keeps a script's source one byte per character only when every
character fits in Latin-1; one above U+00FF (an em dash, an ellipsis, an arrow) makes the whole
module two bytes per character, which doubles what it holds and slows the scanner on every cold
load, the decoder's most of all. The rule is ASCII rather than Latin-1 because it is the
simpler line to state and to check. A comment respells its prose in ASCII; a string, template
or regular expression literal that needs a character spells it as its `\u` escape, so the
runtime value is the same string.

Three readers, one rule (`scripts/ascii_sources.ts`), each failure naming the file, the line,
the column and the character:

- **The sources** (`scripts/ascii_sources_test.ts`, in `test:node`): every script beneath
  `crates/tsv_wasm/npm/` and `crates/tsv_napi/npm/` (the facade, the entries, `cli.js`, the napi
  loader, and the generated tape decoder, whose generator, `scripts/tape_gen.ts`, writes ASCII),
  and the `///` doc comments of `crates/tsv_wasm/src/lib.rs`, which wasm-bindgen copies into the
  glue as JSDoc. A directory listing, so a new script is held the day it appears (the directories are flat; a subdirectory is not walked).
- **The patcher's generated entries** (`scripts/patch_npm_package_test.ts`, in `test:node`):
  every script the patcher stages for the format and parse variants over a synthetic glue, its
  appended `reinstantiate` hook and the real checkout's sources included.
- **The staged packages** (`validate:artifacts`): every script each wasm package's `files`
  declares, the real wasm-bindgen glue included, and a declared script the staging lacks.

**Blind spots.**

- **The native loader's staged copy is not read.** Its scripts are the sources above plus
  `version.js`, which `build_napi_packages.ts` writes from a fixed ASCII template and a version.
- **Declarations are out of scope.** A `.d.ts` is never loaded by a runtime, so it may carry
  any character.
- **The glue's other inputs.** wasm-bindgen's own output, and any doc comment a `#[wasm_bindgen]`
  item outside `crates/tsv_wasm/src/lib.rs` carries, are read only staged.

## Canonical-Pin Agreement Audit (`pins:audit`)

```bash
# scripts/check_canonical_pins.ts --pins. Read-only, under Node; no build, no sidecar.
npm run pins:audit
```

**What it proves.** That the canonical oracle is *one* version rather than several — and,
since a version and an option are both pins on what the oracle EMITS, that the prettier
OPTIONS agree too (`benches/js/lib/canonical.ts` `PRETTIER_OPTIONS` vs the sidecar's inline
call, `check_prettier_option_agreement`). The three pin sites that must name each canonical
package at one exact version:

1. `crates/tsv_debug/sidecar/package.json` `dependencies` — the sidecar's manifest, exactly
   the five canonical packages;
2. the root entry of `crates/tsv_debug/sidecar/package-lock.json` — what `npm ci` installs,
   naming nothing the manifest doesn't;
3. `benches/js/package.json` `dependencies` — what the bench and conformance gates run.

The lock must then install each canonical package exactly once, at the top of its flat tree
(`node_modules/<name>`), at that version, and nest nothing: a `node_modules/a/node_modules/b`
key is a second copy of `b`, and one `acorn` is what lets the TypeScript plugin extend the
parser it imports. The sidecar's `.npmrc` must equal the root's byte for byte (npm reads only
the prefix's own `.npmrc` for `npm ci --prefix crates/tsv_debug/sidecar`, so the root's
`ignore-scripts` and `min-release-age` reach the sidecar only through the copy), and its
`engines.node` the root's.

Drift here silently grades fixtures and corpora against a different oracle than the bench
measures. That the INSTALL is the lock's is the actor's check, made before each sidecar
spawns (`check_install` in `crates/tsv_debug/src/sidecar/actor.rs`): a lock changed since the
last `npm ci`, or an installed package whose `package.json` names another version than its
lock entry (or is gone), is refused rather than graded against. An edit to any other file
inside the install isn't seen.

**Why it gates early in `npm run check`.** It is a **repo fact**: nothing outside the repo
can change the verdict, so it holds on a clean checkout — and its failure invalidates the
fixture grading `cargo test` does later in the same chain, which is the cheapest thing to
learn first.

**`LOCKED_TRANSITIVE` — the pin with no sibling.** The lock also pins what no manifest
names: the oracle's own transitive dependencies, which float on THEIR declared ranges. Today
that is `esrap`, the printer that emits the JS `svelte.compile()` returns and therefore the
effective oracle for every compile fixture — which svelte depends on by a caret range.
Without the lock the compile oracle's output can change with no version in this repo
changing and no pin site able to see it — esrap 2.3.1 did exactly that, ceasing to drop a
string-literal specifier's `as` alias and silently staling committed fixtures with
`npm run check` green. Bumping one is a deliberate oracle move — regenerate the
lock, re-run `npm run compile:fixtures:validate`, update the constant, all in one change.

**Blind spots.**

- **Agreement is not correctness.** It proves the sites say the same thing, never that the
  thing they say is right or current. A wrong version pinned in every site passes.
- **`LOCKED_TRANSITIVE` names only `esrap`.** Every other transitive dependency is pinned by
  the lock but unreviewed — a regeneration moves them silently unless someone diffs the lock.
- **It cannot see oracle freshness.** A pin can be perfectly self-consistent and still grade
  against stale committed expectations. For the compile fixtures that is
  `compile:fixtures:validate`'s job — the only check that grades them against a LIVE compiler —
  which is why `npm run conformance` preflights it.

**Maintenance counterpart: `npm run pins:lock`** (`scripts/regen_sidecar_lock.ts`), not an
audit: `npm install --package-lock-only` in the sidecar's directory, which resolves what
`package.json` names and the lock doesn't hold yet and keeps every locked entry (re-resolving a
locked transitive is deleting the lock first, its own deliberate act). It reaches the
registry, so it's run by hand after a pin bump. `--check` asks, offline, in a scratch copy,
whether npm would change the lock as `package.json` and the lock stand (a lock holding
everything `package.json` names needs no registry); `--allow-fresh` opts past the `.npmrc`'s
`min-release-age` supply-chain window, needed ONLY to take a version published in the last
day. Not gated: `pins:audit` already holds the manifest and the lock's root entry together.

## Checkout-Alignment Audit (`pins:audit:checkouts`)

```bash
# the same script's other mode (--checkouts), the one that runs git: with no git on
# PATH the drift half cannot run (the audit reports it unchecked).
npm run pins:audit:checkouts
```

**What it proves.** That this machine's `../svelte` and `../acorn-typescript` clones are the
version the pins say they are. The fixtures gates grade INPUTS from those suites with the
PINNED npm parser, and their SANCTIONED / KNOWN_GAPS ledgers are path-keyed against them, so a
skewed checkout silently grades different inputs than the oracle version defines (and rots the
ledgers). An ABSENT checkout is skipped with a note; a PRESENT-but-mismatched one FAILS, and so
does a present one whose version file can't be read. This
is the hard half of the guard — the gates themselves only WARN on skew and catch it indirectly
via their exact `scanned` count pins, which a skew that happens not to move the count slips
past. `../prettier` is deliberately not gated: its suites' expected output is computed live per
file (no path-keyed ledger to rot) and the checkout legitimately rides `-dev` versions —
`doctor` reports it instead.

**Why it is NOT in `npm run check`.** It is an **environment fact**, and nothing in `check`
reads those clones — so a skew there cannot change a committed-tree verdict, and failing on it
would be pure collateral damage: the chain halts and the real regressions go unrun. It
preflights `npm run conformance` instead, whose legs do read them; `doctor` reports both
modes ahead of time. Passing neither flag runs both, which is what `doctor` does.

**Checkout drift is warn-only, by design.** A version string only bumps at release, so upstream
commits landing in between change a graded suite with no version signal at all — precisely how
the count pins went stale unnoticed. Each checkout's HEAD — or, for the `../corpora` snapshot,
the id of its `collections/` tree, so the snapshot repo's tooling commits are not moves — is
compared against the id `GATE_CHECKOUT_IDS` records it was measured at
([gate_counts.md](gate_counts.md)) and a move is reported, never failed: the count pins are the gate, this is the diagnosis, so when one
trips "the corpus moved" is distinguishable from "tsv regressed" at a glance rather than by
reverse-engineering. A moved commit pin says which way it moved, asked of the clone's own
objects (`git merge-base --is-ancestor`, replace refs and grafts ignored): ahead
of the measured commit, behind it, diverged from it, or unknown with the reason: the clone lacks
the measured commit, the clone is shallow (its history stops at the boundary, so commits on
either side of it would read as diverged), or git couldn't tell, in its own words. A moved snapshot
says which collections were added, changed or removed since the recorded commit, and whether
`COLLECTIONS` places each (a move of unplaced ones alone moves no count), when the clone holds that
commit. Only a deliberate pull ahead re-pins; a
checkout behind its measured commit is moved forward, since a re-pin there would record an older
suite. The harvests' pinned-count failures say the same first, naming any checkout they read that
is not at its measured commit.

A present checkout in which git can't read the recorded object (not a git checkout, the pinned
subtree gone, git refusing the repository) WARNS beside the moves, naming what git said: its drift
is unknown, not absent, and an unknown drift is no louder than a known one. The passing line,
the one `doctor` shows, names it too.

**Blind spots.** Absent checkouts are skipped, so a machine without the clones passes
vacuously, and a present one git can't read passes with its drift unmeasured, warned rather
than failed. Alignment is a version-string comparison — it says the checkout is the pinned
*release*, never that the pin is the right one — and, like
[`pins:audit`](#canonical-pin-agreement-audit-pinsaudit), it cannot see whether the committed
expectations that oracle produces are still fresh.

## Authoring-Independence Audit (`authoring:audit`)

The doctrine this gate enforces — what counts as "one document", which holds are deliberate, and
the enumerated dual-stable remainder — is [§Authoring Convergence
Philosophy](./conformance_prettier.md#authoring-convergence-philosophy). ⚠️ Read the blind spots
there before treating a green run as evidence: this audit fails on **non-idempotency only**, so
the `diverge (dual-stable)` bucket — sanctioned holds and accidental ones alike — is reported but
never graded and carries no ratchet file.

```bash
cargo run -p tsv_debug authoring_audit                  # audit tests/fixtures (pure Rust)
cargo run -p tsv_debug authoring_audit ../corpora/collections/zzz/src    # audit a real codebase
cargo run -p tsv_debug authoring_audit ../corpora/collections/zzz/src --prettier --dump-dir /tmp/audit
# Also: --json, --verbose, --site-limit N (sites per FILE — named apart from the sibling
# audits' --limit, which caps files), --examples N.
```

Probes whether the SAME logical document, authored with different boundary whitespace,
formats to ONE tsv fixed point — stronger than the corpus idempotency sweep, since a formatter
can be idempotent yet authoring-DEPENDENT (two authorings settling on two different stable
outputs). Svelte only. Two mutation families, never a blank line (Tier-1 significant) and never
inside `<pre>`/`<textarea>`; the element expansion a mutation may trigger is the property under
test:

- **BETWEEN siblings** — space↔single-newline only. Inter-node whitespace is render-SIGNIFICANT
  (it collapses to one space, it doesn't vanish), so the run is reshaped, never created or
  destroyed. Both forms collapse identically ⇒ safe.
- **At a tag's CONTENT BOUNDARY** — hug↔space↔newline, i.e. the run IS created and destroyed.
  Svelte 5 removes start/end-of-content whitespace at compile, so all three authorings render
  identically. This is the family that catches a formatter letting a render-free character pick
  the layout (the delimiter-dangle class). Fits-inline content is probed too — tsv trims a
  render-free boundary run even when the content fits (`<span> text </span>` →
  `<span>text</span>`, the Svelte-mirror trim; fixture
  `inline_boundary_whitespace_prettier_divergence`, conformance_prettier_svelte.md §Svelte:
  Inline content block-style), so hug↔space↔newline reach ONE fixed point at every content
  boundary outside pre/textarea. Sanctioned residual: a BOTH-side newline-authored boundary
  around an ELEMENT child keeps its multiline layout (newlines are intent; text-only content
  glues regardless — width alone decides), so its single-boundary mutants settle glued —
  reported dual-stable, deliberate.

⚠️ The audit's own whitespace class is `is_collapsible_ws_char` (`[ \t\n\r]`), never Rust's
`is_ascii_whitespace`. Every site it finds is spliced over WHOLESALE, so a character it wrongly
counts as whitespace is one the mutation DELETES — the mutant is then a different document, and
its second fixed point is a fact about the instrument rather than about the formatter. With the
wide class a form-feed-bearing document reported 11 spurious dual-stable sites where its NBSP
twin (the same document, same classification) reported 2.

**Verdicts.** Per site, pure Rust: converge / diverge (dual-stable) / diverge
(NON-IDEMPOTENT); exits 1 on any non-idempotency — site-level, and also a base-non-idempotent
FILE (one whose own format isn't a fixed point). Such a file is excluded from the authoring
analysis (its fixed point is undefined, so the converge/diverge verdict would be meaningless),
but the exclusion is not a reason to pass the run — that is how a whole-file reflow could sit
here reported-but-green. Gated in `npm run check` via the `authoring:audit` task — which
scans tests/fixtures ONLY, so point it at a real codebase too: findings live there (a
non-idempotent fill 2-cycle was green on fixtures while failing on ../zzz).

⚠️ **That file-level rule is a constraint on FIXTURE DESIGN, and this is the only gate that
states it.** The walk takes every `.svelte` under tests/fixtures whose own format is claimed
stable — `output_prettier.*` included — so a `_prettier_divergence` whose prettier form tsv
does NOT hold stable fails `npm run check` HERE, while `fixtures:validate` (and the
`fixtures_tests` that `check`'s later `cargo test` leg runs) reports the fixture green (`fixtures:validate` grades `output_prettier` by F2 alone: it is
prettier's output of `input`, and carries no tsv claim). It bites when prettier's form is
*mangled* rather than merely different, since tsv often re-mangles it: prettier deletes the
separator in `@supports (a: x\#FFF 0.5px)` → `x\#FFF0.5px`, and tsv formats THAT to
`x\#FFF00.5px`. Pick the divergence's case so prettier's own output is a tsv fixed point — the
same divergence with an integer (`x\#FFF 5px` → `x\#FFF5px`) is stable on both sides and pins
the identical claim.

**`--prettier`** adds sidecar triage: (a) tsv diverges where prettier converges (bug); (b) tsv
converges where prettier diverges (a _prettier_divergence to pin, the space_after_block class);
(c) both diverge (sanctioned, e.g. Tier-2 element expansion). `--dump-dir` writes byte-exact
repro artifacts per hard finding — the basis for a fixtures-first fix.

**Containment.** Each file's tsv-side work (the prettier pass: each sync piece) runs under
catch_unwind with the default panic hook suppressed, like the pristine sweep and the injection
audits — a panic is a PANICKED entry (path + message, exact count, bounded sample) and the walk
continues; it FAILS the run. Needs the corpus profile's panic = "unwind"; a stack overflow is
not a panic and still aborts.

## Paren-Authoring Independence Audit (`paren:audit`)

The sibling of the whitespace audit above, on a different equivalence: a redundant paren
carries no authoring signal, so the two spellings of one document must reach one fixed point.
**Two site classes**, sharing the verdict, the containment and the zero tolerance and
differing only in the splice: same-operator **logical re-association** (below) and the
**relational `<`…`>` chain** ([its own subsection](#the-relational-chain-class)).

Start with the logical one: `a ?? b ?? c` and
`a ?? (b ?? c)` are **one document**, so tsv must format them to one output. Prettier says so
structurally — its parse postprocess (`../prettier/src/language-js/parse/postprocess/index.js`,
`onLeave(LogicalExpression)` → `rebalanceLogicalTree`) rewrites `a op (b op c)` into
`(a op b) op c` whenever `node.operator === node.right.operator`, recursively, for both the
`babel` and `typescript` parsers, so by the time its printer runs the two authorings ARE the
same tree. The doctrine is [§Authoring Convergence
Philosophy](./conformance_prettier.md#authoring-convergence-philosophy); this is its one
non-whitespace instance, and unlike the whitespace one it has **no dual-stable remainder** — a
redundant paren carries no authoring signal either formatter honors. (Authored pairs in an
open type-argument region ARE held per authoring, for soundness rather than as a signal: item 8
of the doctrine's enumerated remainder. The logical splice can reach one kind:
`f(a && (b && c < d), e > (g, h))` keeps its pair, so splicing that pair into the bare
`f(a && b && c < d, e > (g, h))` would be reported as a finding though both spellings are meant.
No fixture holds such a bare chain; `tests/relational_sibling_authored_pair.rs` pins the shapes.
Neither site class below splices any other held pair.)

**Why it exists.** tsv cannot rebalance: acorn keeps the right-nested shape and tsv's wire must
match it (the drop-in AST contract, priority #1). So every rule prettier asks of the rebalanced
tree, tsv asks through a rebalanced *view* — `BinaryExpression::rebalanced_right`, or the
printer's own `flattenable_right`, which also stops at a pair it keeps — named for prettier's
`isUnbalancedLogicalTree`. That is a per-rule obligation across every caller, and **a
rule left on the raw `binary.right` is invisible on every paren-free authoring** — which is
every authoring a formatted corpus contains, since tsv's own output normalizes the parens away.
One half of `should_inline_logical_expression` was exactly that: it passed every fixture *and*
the whole `corpus:compare:format` gate, and only a hand-written paren-nested twin exposed it.
Nothing else enumerates that twin.

### The relational chain class

A `>` whose left operand is a `<` gets a paren pair around that operand, since the bare
`<`…`>` could re-lex as a type-argument list once printed
([conformance_prettier_ts.md §Relational chain type-argument parens](./conformance_prettier_ts.md)).
The pair is keyed on the two operators, but which tree there is to print is the parser's, whose
type-argument lookahead reads **bytes** — which head the region opens with, and where its scan
stops — so a redundant paren is exactly what can move its answer while leaving the program
alone. **Two splices per such node**, each a pure insertion around a whole operand:

- **the chain** — `a < X > c` against `(a < X) > c`, which moves where the region's scan stops;
- **the operand** — `a < X > c` against `a < (X) > c`, which moves which HEAD the lookahead
  dispatches on.

No other standing gate can see a pair one twin takes and the other does not, since each
authoring is idempotent on its own and only a twin shows the two fixed points. Nothing re-associates here, so
the logical splice's re-association argument has no counterpart; what the splice preserves, and
what it does not, is `ParenAuditCommand::twin_exclusion_reason`'s subject (below).

**What this class does not grade.** Whether tsv's own parse reads the output back as the chain
is a separate property: every audited chain prints with its pair, and what stands in for a gate
is the as-authored reparse legs (`roundtrip:audit`, `gaps:audit`, `fuzz:audit`). A region whose
`<` is a comma list's own element takes no pair and is no site here.

**Excluded sites: a twin that is not the same document.** The relational splice is
tree-preserving *in the language* — parenthesizing a whole operand changes no program — but not
under tsv's own parse, because a paren around a `<` operand can still move it: the
type-argument lookahead's `(` head arm grades the shell's CONTENT, so a twin whose content opens
a type-argument list opens a region its paren-free twin does not. Where that content parses as a
type the twin is a DIFFERENT TREE (`p < (readonly(b)) > (t, u)`, a call with type arguments to
tsv and a comparison chain to acorn); where the content opens a region whose body then fails to
parse as a type, tsv REJECTS the twin (`p < (keyof.a) > (t, u)`, which acorn reads as the
comparison chain its paren-free twin is, and which tsc rejects outright). An arithmetic twin
such as `x < (1 + 2) > (t, u)` is not one of these: both authorings read as the chain.
Either way it is a parse-oracle divergence rather than a formatting question, so the
site is excluded and **counted in the report** — the way a comment-bound one is. That count is
not pinned: it is a function of whichever seed set the invocation was handed. The excluded
sites are ENUMERATED, not only counted — each one (path, line, column, class, reason, the twin's
own text) is emitted in `--json` (`excluded_sites`) and printed by `--list-excluded` — because a
class that stops being the same document on both spellings is indistinguishable, from the count
alone, from a fresh tsv-only over-rejection. The two reasons are named apart: `rejected` (tsv's
parser refuses a spelling the bare one accepts) and `different tree` (both parse and the shell
moved the reading). `twin_exclusion_reason`
is asked of the relational classes only; the logical splice re-associates a tree acorn builds
the same either way, so a twin that fails to parse there stays the loud `variant parse error`
finding it always was.

**Two vacuity floors, and the second is opt-in.** Both classes share the total floor (every
site, `check_graded_nonzero`), which holds on any corpus: a logical chain is ordinary code. The
relational rows get a second, **per-class** floor spelled `--require-relational`, because a
vacuity floor is a claim about the SEED SET rather than about the audit. Nobody writes
`a < b > c` in real code: over the `../corpora` snapshot both relational rows are legitimately
**0**, and that zero is the corpus's shape, not a class that stopped enumerating. The class
lives in the fixture tree (`tests/fixtures/typescript/expressions/binary/relational_*`), so the
**fixture-tree gate** — `npm run paren:audit`, which `npm run check` runs — is the one
invocation that passes the flag, and the **real-code leg** of `audit:corpus` deliberately does
not. A flag rather than a `paths`-contains-`tests/fixtures` sniff: an explicit switch is
greppable and cannot silently mean the wrong thing on a subtree run, and a **narrowed** run
under the flag fails its floor, like a ratchet's refusal of a narrowed `:update`.

```bash
cargo run --profile corpus -p tsv_debug --features _internal_audits paren_audit
cargo run --profile corpus -p tsv_debug --features _internal_audits paren_audit ../corpora/collections
# Also: --json, --limit N (files), --examples N (findings shown, default 20), --dump-dir DIR
```

For every same-operator logical chain in the formatted base, the audit inserts the redundant
parens that re-associate it one level (`a op b op c` -> `a op (b op c)`), and for every
relational `<`…`>` chain each of its two shells, then requires the twin to format back to the
base, byte for byte. Pure Rust, no sidecar — one format per site; defaults to tests/fixtures;
exits 1 on any finding; ~1.4 s over tests/fixtures. `--dump-dir DIR` writes a byte-exact repro
per finding (base / variant / ftry / ftry2 + note.txt, the same set
`authoring_audit --dump-dir` writes) — the seed a fixture is made from without re-deriving the splice by hand.

**The splices.** The LOGICAL mutation is a pure two-character insertion, and each of its three
soundness facts is a property of the acorn wire rather than an assumption about the text: both
offsets are token boundaries; the close offset is the OUTER node's end (`lastTokEnd`), so it
lands past every closing paren the node holds, and a group opened inside the spliced range also
closes inside it; and `&&` / `||` / `??` re-associate (all three short-circuit left to right).
`LogicalExpression` carries exactly those three operators, which is why the walk keys on the
node TYPE and not on an operator list — a `BinaryExpression` (`+`, `&`) is not re-associable
and prettier does not rebalance it. The RELATIONAL splices are insertions too, with none of
that argument to make — nothing re-associates; their own precondition is that tsv reads the
twin as the same document, which is checked per site. The walk is over the WIRE, so one
enumerator covers a `.ts` module and a Svelte component's <script>, template expression, block
head, attribute and `{@const}` alike.

**Verdicts**: converge / DIVERGE (dual-stable) / DIVERGE (non-idempotent) / variant parse
error. Everything but converge FAILS — there is no sanctioned remainder here. A variant parse
error would falsify the splice's own soundness argument, so it is a finding about the
instrument, never a pass. A base-non-idempotent FILE also fails, as in `authoring:audit`:
excluded from the re-association analysis ("formats back to the base" is meaningless without a
fixed point), but not a reason to pass the run. **Containment** is also `authoring:audit`'s:
per-file catch_unwind with the default panic hook suppressed, a panic a PANICKED entry that
FAILS the run while the walk continues; a stack overflow still aborts.

**Graded as a hard gate, not a ratchet — measured before deciding.** Zero findings over
`tests/fixtures` (1,377 logical sites), the `../corpora`
snapshot (2,530), `../prettier/tests/format` (225),
`../svelte/packages/svelte/src` (684) and `../acorn-typescript` (116), with all three
operators exercised in each. The per-class table is printed for exactly that reason: a zero
row is a corpus gap, not a pass — which is also why the relational rows carry a floor of their
own rather than reading their real-code zero as coverage.

It gates twice, on `tests/fixtures` in `npm run check` and over **real code** as a leg of
[`audit:corpus`](#the-corpus-bundle-auditcorpus) — the real-code corpus carries more logical
chains than the fixture tree, and the class it grades is one no corpus of
formatted code can show on its own. The prettier suites are deliberately not a seed there: a few of their files
are not tsv F1 fixed points, which this audit reports as a failure of its own, and that question
belongs to the bundle's F1 sweep.

**Positive control (the logical class).** Reverting that one-line fix
(`binary.rebalanced_right()` →
`binary.right`) turns the fixtures run red with **30 findings across 11 files**, ten of which
are ordinary fixtures that predate the bug — so this audit would have caught it automatically,
from the corpus as it already stood. The `../corpora` snapshot also goes red (2 findings), on
the same corpus that `corpus:compare:format --all` passed clean at the time.

**Positive control (the relational class).** Reverting the `(` head arm's relaxed look-through
in `type_arg_head_commits` — so a parenthesized `<` operand commits on bracket matching and the
follow token alone, the shape a head test that grades nothing has — turns the fixtures run red
with **22 findings across 6 files**, every one on the `< > operand` row: `a < (arr[b - 1]) > c`
then takes a pair its paren-free twin does not. Nothing else enumerates that twin — each
authoring is idempotent on its own, so the two fixed points are invisible until one document is
spelled both ways.

**Blind spots.**

- **The relational class probes `<` under `>` only** — the one join the rule is keyed on. A `<`
  under any other operator, and a `>` over any other operand, take no pair, so a shell there is
  the general redundant-paren question the last bullet names.
- **A relational site whose twin tsv does not read as the same document is excluded**
  (`twin_exclusion_reason`, above). Counted in the report, not dropped silently. The divergence
  itself is a parse question, but no parse gate sees these twins — the audit synthesizes them,
  and no fixture or corpus file holds them — so the count printed here is where they surface.
- **CSS has no expression grammar**, so `.css` seeds hold no sites at all; the audit's subject
  filter is the Svelte + TypeScript families.
- **Only the paren-INSERTING direction.** Sites are enumerated from tsv's own fixed point, which
  normalizes the parens away, so a chain reaches this audit paren-free. Were tsv's fixed point
  ever to *retain* a redundant paren, that shape's paren-free twin would go unprobed — that is
  also a prettier divergence, which `corpus:compare:format` grades.
- **One re-association step per node.** A four-operand chain contributes one site per
  same-operator node, each re-associating one level; the fully right-nested composition is not
  enumerated. One step is what turns `binary.right` from a leaf into a `LogicalExpression`,
  which is the whole signal.
- **A site whose `(` would land after a forward-binding block comment is excluded** — the splice
  would re-bind a JSDoc cast or a bundler annotation (`err && /** @type {any} */ (err).name && …`
  becomes `err && /** @type {any} */ ((err).name && …)`, where the cast now annotates the whole
  chain), making the twin a different document. Every divergence the corpus produced was
  exactly this. The count is printed rather than dropped silently — an audit that quietly stops
  probing a class reads like one that finds nothing in it. Paren-vs-comment binding is
  [`binding:audit`](#commenttoken-binding-audit-bindingaudit)'s subject, where a migrating paren
  IS the finding. A **line** comment stays in scope: it runs to end of line, so it binds backward
  and cannot be a cast or an annotation — save one the coarse `*/` test cannot tell from a block
  close, a `//` whose own text ends in `*/`, which is over-excluded.
- **A seed bearing a format-ignore directive is skipped**, like the injection audits: a frozen
  region reproduces the inserted parens verbatim, which is correct behavior and would read as a
  divergence.
- **Same-operator only**, because that is precisely what prettier rebalances. `a || (b && c)` is
  a different tree in both formatters and its parens are load-bearing.
- **The general redundant-paren class is larger than this slice.** Wrapping *any* expression in
  parens and requiring one fixed point is a strictly stronger instrument; it needs a
  `preserve_parens` reparse for the removal direction, and its findings would mix the deliberate
  paren retentions (a cast's shell, a required operand pair) with real bugs, so it wants its own
  triage rather than this gate's zero tolerance.

## Print-Width Razor Sweep (`razor:audit`)

```bash
# razor_audit - walk each Svelte seed ACROSS the print-width razor and grade the
# output at every width. Pure Rust, no sidecar. Defaults to tests/fixtures, .svelte
# seeds only. Exits 1 on any finding.
cargo run --profile corpus -p tsv_debug razor_audit                 # sweep all fixtures
cargo run --profile corpus -p tsv_debug razor_audit --width 8       # cheaper/narrower sweep
cargo run --profile corpus -p tsv_debug razor_audit ../corpora/collections/zzz/src   # sweep a real codebase
# Also: --json, --jobs N, --limit N.
```

**The dimension no other gate varies.** `authoring:audit` mutates the *spelling* of a
document's whitespace and `paren:audit` its parenthesization, `fuzz:audit` mutates its
*structure*, `gaps`/`blanks` inject at *sites* — every one of them formats each document at the
single width its content happens to have. The Svelte
inline-layout family's bugs are **width-keyed**: a rule fires only once a construct crosses
column 100, so a document one character short of the razor exercises none of it. This audit
supplies that variation by padding a text word, which shifts everything downstream by `k`
columns, so `--width k` formats each seed at `k + 1` geometries instead of one. Seeds are
padded from their own **fixed point**, not from the bytes on disk, so the sweep perturbs one
known geometry rather than confounding width with the first format's reflow.

**Two properties per width, and neither subsumes the other:**

- **F1** (`format(out) == out`) catches the half where two authorings of one document disagree
  forever.
- **The line-head boundary space** catches the half F1 **cannot see**. When a text run's
  leading boundary is baked into its first word instead of claimed as a break point, the space
  rides the fill's fresh-line drop to the head of a continuation line — and after a predecessor
  whose break is *forced* (a tag, a component, a `svelte:*`), that mangled form keeps its own
  break under every authoring, so it is **its own fixed point**. F1, the fuzzer, the round-trip
  and `render:audit` all pass straight through it (the space is render-free — Svelte collapses
  the run to one space either way); only a column separates the two forms.

**The oracle is structural, and that is measured, not assumed.** A raw text scan for "line
starts with indent + a space" is unusable: hundreds of lines across the fixture tree's own *output*
files already do, dominated by block-comment continuations (` *`, ` */`), expression alignment
(` )`, ` }`), multiline attribute values and `<pre>` content — all legitimate. So the scan asks
the **parse**: a violation is a space at a line head *inside a fragment `Text` node*. The
exclusions mirror the printer's own verbatim-emission dispatch rather than re-deriving a rule
— `<pre>`/`<textarea>`, `<script>`/`<style>`, a foreign-language `<template>`, non-`Fragment`
text decodings, and format-ignore in **both** its node and **range** forms. (Missing the range
form would be a real false-positive class: it would accuse the author's own frozen bytes.)

**Validated against a known bug rather than asserted.** Built pre-fix (the tail-boundary claim
reverse-applied, gated on an `objcopy .text` comparison so no stale binary could fake either
column), it reports 2412 findings — every one inside the fixture that pins that bug, both
kinds, zero false positives; on the fixed tree it reports **0** across 45,905 graded widths.

**What only it can see.** A fused element+tail measurement at an inline-sibling wrap is an F1
break at every width where the wrapped element lays its own content out block-style — and no
other gate can see it, because the strayed pass is reachable only at widths no fixture happens
to sit at; the sweep reaches it past `--width 17` (`inline_sibling_drop_tail_wide_long_prettier_divergence` pins the
razor). Green over both the fixture tree and real code, and gated in `npm run check` (~2 s at
the default width on a 12-core box — by far the heaviest as-authored walk, and the one the
shared sweep's worker pool buys the most: ~14.6 s at `--jobs 1`).

## Format→Reparse Round-Trip Audit (`roundtrip:audit`)

```bash
cargo run -p tsv_debug roundtrip_audit                              # audit tests/fixtures
cargo run -p tsv_debug roundtrip_audit ../prettier/tests/format/js ../corpora/collections/zzz/src
cargo run -p tsv_debug roundtrip_audit --gate                       # the check gate (pure Rust, tests/fixtures)
npm run roundtrip:audit:prettier                                   # the check gate's second scope (the prettier suites)
cargo run -p tsv_debug roundtrip_audit --gate --canonical-all ../prettier/tests/format  # thorough
cargo run -p tsv_debug roundtrip_audit --canonical-all --verbose ../prettier/tests/format/typescript
# Also: --no-render, --verbose (AST diff per finding), --limit N, --json
```

Corpus-scale "does format(src) reparse to the SAME document?". It catches the class the other
gates can't see: output that mis-delimits but loses no characters (attr='a"b' → attr="a"b",
`+(+x)` → `++x`) — corpus:compare:format's SAFETY is char-frequency, BLIND to
delimiter/structure corruption.

**How.** Two phases (tsv-self pre-filter → canonical confirm via sidecar). Parse input and
formatted output and take the NODE-POPULATION CENSUS of each — every node by `type`, minus the
wrappers and separators the formatter rewrites by design (whitespace Text, EmptyStatement,
union/intersection/paren/instantiation/chain shells, directive shorthand values), plus every
word of template text, read across a fragment's text siblings as the page renders them, so a
word that straddles a hoisted section or a comment is one word; `node_conservation_diff`'s
table is the invariant. Then reduce each to a STRUCTURAL SKELETON (node-tree shape + `type`,
erasing reformattable leaf scalars, acorn `extra`, and per-node comment ATTACHMENT — the root
`comments` array still pins every comment's presence + kind, the leaf check its text) and
compare, so legit reformatting doesn't read as corruption.

**Buckets.**

- {tsv,canonical}_unreparseable — the prize: output the parser rejects;
- {tsv,canonical}_node_loss — a node dropped / duplicated / re-typed: the class the skeleton
  SEES but filed into the render-noisy divergent bucket, which is how a glued element run
  before a block printing only its last member shipped; zero-tolerance, no ratchet;
- {tsv,canonical}_leaf_corruption — the skeleton holds but conserved leaf text changed;
- {tsv,canonical}_divergent — structural change;
- read_error, format_error, canonical_rejects_input and canonical_diverges_on_input — skips
  that carry no verdict.

The gate buckets read zero on real formatted code; the divergent bucket there holds only
template files where a whitespace Text node appears or vanishes beside a BLOCK element —
real document drift for this audit's deliberately narrower question (see `render_browser`'s
module doc), render-free for the compiler (`render:audit` grades the same files equivalent) —
so point it at the delimiter-dense prettier suites for the work-list.

**Modes.** `--gate` fails on the *_unreparseable, *_node_loss and *_leaf_corruption buckets
(divergent is render-model noise over tests/fixtures). A bare `--gate` runs phase 1 only, via
a population-only fast path (reparse + the node census, no skeleton / leaves; pure Rust, no
sidecar) that censuses each side's wire BYTES and builds no AST tree at all, since the tree is
what the skipped checks wanted — the `npm run roundtrip:audit` check gate, a cheap tripwire
over tests/fixtures with its real yield on external corpora. `--canonical-all` confirms every
file (also guards canonical_unreparseable: tsv's parser accepting output the real parser
rejects). The full (non-gate) run is a diagnostic: it reports every finding bucket and exits 0
(the divergent bucket over tests/fixtures is Svelte-reflow-noisy vs render_normalize's simpler
whitespace model).

### Two scopes in `check`, and why the second one is opportunistic

`npm run check` runs the audit twice: over `tests/fixtures` (`roundtrip:audit`) and over the
pinned Prettier format suites (`roundtrip:audit:prettier`, ~0.17 s on the binary
the first leg already built; the first leg is ~0.9 s over `tests/fixtures`, about two thirds of
it the format itself and the rest emitting both wires and censusing them — see the command's
module doc for the measured board). The second scope is not redundancy — it is the only corpus in
`check` that is **not format-stable**. The fixture tree cannot contain the input shape that
triggers a valid→unreparseable regression, which is how a statement-head paren strip
(`for ((let) of foo);` → `for (let of foo);`, output tsv's own parser rejects) sat behind a green
`check` while prettier-suite files caught it on the first run.

Its corpus is a **sibling checkout**, so it is read opportunistically: present ⇒ it gates,
absent ⇒ a loud `NOT RUN` line and exit 0. That keeps `check` runnable on a bare clone (the CI
`check` job has no sibling checkouts at all), and it is sound here in a way it would not be for
a count-pinned gate — this audit asserts an invariant, so a finding fails wherever it occurs and
a smaller corpus can only cost coverage, never soften a verdict. A *partial* `../prettier` (the
checkout exists but a listed suite does not) warns per suite and audits the rest; one holding
none of the suites has nothing to grade, so it names them and exits 1. The suite list
is shared with [the corpus bundle](#the-corpus-bundle-auditcorpus) from
`scripts/roundtrip_audit_prettier.ts`, so the cheap leg and the release-cadence one cannot drift.

### Standing to grade: `canonical_diverges_on_input`

The canonical phase asks whether the formatter changed the document **as the canonical
parser reads it**. That question is only well posed while both parsers are reading the same
document, so the phase first checks that canonical's node census of the *input* matches
tsv's. Where it does not, the file is skipped as `canonical_diverges_on_input` — the same
standing-to-grade question `canonical_rejects_input` already answers in its extreme form,
where canonical produces no tree at all.

The skip is what it is because the two parsers **do** disagree in places, deliberately, and
every such disagreement would otherwise read as node loss: tsv formats the program *it*
read, the output is a form both parsers then agree on, and the census delta across the
format is the divergence closing rather than a node the formatter dropped. Every member is
cataloged in [conformance_svelte.md](./conformance_svelte.md) — a class-member `static`
across a line break, `export default abstract⏎class`, the type-assertion-vs-generic-arrow
reading and an `each` block's optional-member context annotation under §TypeScript
Corrections, the `:nth-child(… of …)` selectors and the consecutive combinator under §CSS
Corrections, the entity decodings under §Entity Decoding Corrections — and in every one of
them tsc, prettier, or the spec grades tsv right and the canonical parser wrong.

It stays **tight**, which is the property that makes it safe: its fixture hits sit in
fixture directories whose own `_svelte_divergence` / `_svelte_prettier_divergence` suffix
already declares the parse divergence, save the two variant-only cases below, so the census
rediscovers the declared set from the other side; the pinned prettier suites reach it only
rarely. The two variant-only cases are
[class/abstract/export_default_line_break](../tests/fixtures/typescript/declarations/class/abstract/export_default_line_break/)
and [class/modifier_line_break](../tests/fixtures/typescript/declarations/class/modifier_line_break/),
where the divergence is reachable only from an `unformatted_*` **variant** — and a variant
tsv parses differently from the canonical parser has no fixture shape to declare it with
([fixture_overview.md §P4](./fixture_overview.md)), so its trees are pinned by
[class_modifier_line_break.rs](../tests/class_modifier_line_break.rs) instead.

**The blind spot it concedes**: a formatter bug that *only* the canonical parser can see, on
a file where the two parsers already disagree about the input. Phase 1 still grades every
such file tsv-vs-tsv, so what is lost is exactly the cell where tsv's own parser is blind to
the corruption **and** the input carries a pre-existing divergence; separating that from a
sanctioned divergence would mean deciding which parser is right, which is
`corpus:compare:parse`'s question, not this audit's. `canonical_unreparseable` is asked
*before* the standing check and so still fires — canonical rejecting tsv's output is a
drop-in violation however canonical read the input.

Nothing else reaches those two. The fixture gate's render-equivalence check (R rules)
compiles each variant and `input` through Svelte and compares the browser-visible render,
so it is blind to anything inside a `<script>` island — both fixtures live in one — and the
`static` case is a class body, which renders nothing at all.

## Comment↔Token Binding Audit (`binding:audit`)

```bash
cargo run -p tsv_debug binding_audit                                  # audit tests/fixtures
cargo run -p tsv_debug binding_audit ../svelte/packages/svelte/src ../prettier/tests/format/js
cargo run -p tsv_debug binding_audit --gate                          # the check gate (HARD only)
cargo run -p tsv_debug binding_audit --verbose ../svelte/packages/svelte/src
# Also: --verbose (in→out bound-subtree per finding), --limit N, --json
```

Does format re-bind a FORWARD-binding comment to a different subtree? Two comment kinds bind to
the token AFTER them: a JSDoc type cast (`/** @type {T} */ (x)` — the parens + comment ARE the
cast) and a bundler annotation (`/* @__PURE__ */ f()` — marks the call side-effect-free). A
paren migrating across such a comment under formatting silently re-binds it (a cast annotating
a wider node, an annotation gone inert). This class is INVISIBLE to every other gate — neither
a cast, a grouping paren, nor an annotation is a public-AST node, so both forms serialize to
byte-identical wire JSON: ast_diff says "equivalent", roundtrip_audit's skeleton can't see it,
corpus SAFETY is char-frequency (the characters only MOVE). Pure Rust, no sidecar. TS-family
files only (.ts/.js/.mts/.cts/…); casts/annotations concentrate in JSDoc-typed JS.

**Signal.** Reparse input + tsv-formatted output with `preserve_parens` (grouping parens become
ParenthesizedExpression nodes), and per glued comment compare the bound subtree. A cast stays
invisible even so (its CommentBoundPair node emits its bare inner), so the audit anchors INSIDE the
cast's `(`. And since the only structural delta formatting can add under preserve_parens is a
clarity-paren (roundtrip_audit gates the rest), the skeleton is compared with
ParenthesizedExpression STRIPPED — the binding-paren signal rides a separate `anchor_is_paren`
flag. So a clarity paren deep inside is not a finding; a GROUPING paren at the anchor is.

⚠️ Both `(` tests ask for a NODE, never for the byte. An arrow's parameter list also opens with
`(` and is the arrow's own syntax, so `/* c */ x => x` -> `/* c */ (x) => x`
(`arrowParens: always`) binds the same ArrowFunctionExpression either way, and a cast-shaped
comment on a bare parameter is not a cast — a byte test calls both re-bindings and reports HARD
on ordinary JS (`arr.map(/* index unused */ x => x.id)`). "No node begins at the `(`" is NOT
the cast test either: a real cast's parens are swallowed by whatever encloses it, so
`(root).head` has a MemberExpression starting right there. Only an arrow begins at its own
parameter `(`.

**Verdicts.** HARD (a parser-owned glued comment re-binds) fails `--gate` — every glued block
comment is owned, so a cast, an annotation, and a plain glued comment alike; SOFT (an unowned
glued block comment, now rare) is informational. A run without `--gate` reports both and exits
0. A bare `--gate` over tests/fixtures is a cheap tripwire (fixtures are format-stable); the
real yield is external corpora, where JSDoc casts + annotations are dense.

## Render-Equivalence Audit (`render:audit`)

```bash
cargo run --profile corpus -p tsv_debug --quiet render_audit ../corpora/collections/zzz/src
npm run render:audit -- ../svelte/packages/svelte/tests  # (--gate baked in)
# Also: --gate (exit 1 on findings), --json, --limit N (0 = unlimited, as in every other audit)
```

Corpus-scale "does `tsv format` change what a Svelte component RENDERS?". Per .svelte file it
compares the browser-visible RENDER KEY of the source against that of format(source). The key
is `svelte compile --generate server` reduced to its visible render (baked template text,
`${…}` holed out, <script>/<style>/comments stripped, whitespace collapsed with block-boundary
whitespace dropped) — equal keys prove equal renders (save the misgrades below), and a
<script>/<style> reformatting that leaves the template alone is correctly ignored.

It is the CORPUS-SCALE arm of the fixture render-equivalence check (the R rules in
`fixtures:validate`), which gates a CURATED corpus whose whitespace variants are hand-authored
to be render-equivalent — a regression guard, close to the least likely place for a render
change to hide. Real code is the exposure, the same gap `audit:corpus` exists to close for the
content-loss class. Invisible to every other gate: corpus:compare:format's SAFETY is
char-frequency (blind — the characters only MOVE), roundtrip_audit's structural skeleton erases
the very whitespace that carries the meaning, and authoring_audit asks the CONVERGENCE question
(do two authorings reach one fixed point), never whether that fixed point renders like the
input.

**Gating.** Needs the sidecar, so NOT in `npm run check` — nor the pure-Rust
`audit:corpus`. Release-gated as a leg of `npm run conformance` (the one leg that runs as a
subprocess), scoped there to the WHOLE `../corpora` snapshot (every collection it vendors,
placed in a corpus tier or not, since this leg pins no count) plus the version-pinned `suite`
checkout, so a live working tree can't move a release verdict; run it standalone on any corpus
after a printer change. Files whose format is a no-op skip the ORACLE (trivially render-equal
by identity) but still carry a verdict, so they count toward the vacuity floor; files Svelte's
semantic ANALYZER rejects are counted as compile-blind (that arm cannot speak there) and do
not.

**What it is blind to: a shape the corpus does not contain.** It grades the files that exist, so
it proves only that formatting preserved the render *of real code* — a render-visible deletion in
a shape no corpus file happens to carry is invisible here, and stays invisible however far the
corpus grows. Measured, not hypothesized: the boundary space before a **run-ending sibling**
(`<p>text1 <span>x</span> <!-- c -->text2</p>`, and its `{@debug}` twin) was deleted for every
container kind, yet a pre/post format diff over **14,318 real `.svelte` files** moved **zero** of
them — the shape occurs in none of them. The mangled form is also its own fixed point, so F1,
fuzz and round-trip are blind by construction, and the comment instruments (ledger, census,
swallow) count *comments*, never the whitespace beside them. Nothing but a fixture reaches this
class, which is why a render-visible finding earns one even when every corpus gate is green
([inline_adjacent_comment_space](../tests/fixtures/svelte/elements/inline_adjacent_comment_space/)).

**What it is blind to: misgrades in the key itself.** Two, one in each direction, come from
reading the compiled template rather than a rendered page, and a third from compiled output that
isn't JS (mechanics beside `HOLE` in `crates/tsv_debug/sidecar/sidecar.ts`; the same key grades
`render_compare` and the fixture R
rules). A **nested `<script>` / `<style>`** is pushed as a template chunk of its own, so the
whitespace on its two sides is never merged the way the browser merges it around an element
with no box: `a<script>…</script> b` and `a⏎<script>…</script>⏎b` are the same page but key
differently — a false finding, which triage must re-grade by hand. And a
**`<svelte:element>`** carries its tag at runtime, so the key never sees a `this="pre"` and
collapses that content as flow: a whitespace change inside it that the browser would render
keys as equal — a missed finding, the direction the audit exists to refuse. And where the
compiler prints something acorn can't parse (TS it doesn't erase, a comment where the grammar
takes none), the key comes from acorn's tokenizer alone, which guesses whether a `/` opens a regex:
a wrong guess usually leaves the component without a key, counted as compile-blind, but one that
doesn't can misgrade either way.

## Verbatim Audit (`verbatim:audit`)

```bash
npm run verbatim:audit                                                    # tests/fixtures
npm run verbatim:audit -- --mutations 300 --seed 7                        # a wider search
npm run verbatim:audit -- --mutations 8 ../corpora/collections            # real code
npm run verbatim:audit -- --whole ../corpora/collections                  # each file as it is, in seconds
```

A format's TypeScript parse proves that a one-line statement, or an object's `key: value` on a line of its own, prints as its own source, and the printer emits the slice without building a doc (`crates/tsv_ts/src/parser/verbatim.rs`). The proof restates the printer's rules, so **a printer rule it doesn't know is wrong output that is valid, and its own fixed point**: no idempotency or round-trip audit sees it, and a fixture does only if one holds the shape. The audit formats each input with the proofs and without them (`tsv_lang::verbatim_probe`, the `_internal_verbatim_check` feature) and fails where the two differ. The printer is the oracle, so a red run never says the printer is wrong.

It formats every seed file; every distinct one-line statement of them, as it is, with each gap changed in turn, and through `--mutations` seeded variations of its tokens, nesting, width and line; and, whole, the margins a random search seldom meets (each comment or stray `;` that can share the line, each host, and a template at each indent of its text, at every width around the limit). The statements over several lines at a file's margin, up to 60 of them, go through `--lines` variations of their lines: one widened to the limit, joined, split, indented, commented, copied or dropped. Each seed file also adds `--programs` generated ones: bodies nested at random, several statements to each, for a rule that takes several parts together or a statement that changes another. A run is repeatable whatever the job count.

- **When it fails**, teach the parser the rule, or have it refuse the statement: a refusal costs speed, never output. Add the shape to `SHAPES`, a property's to `PROPERTY_SHAPES`, or one over several lines to `LINES`, if few fixtures hold it.
- **A new printer rule is its blind spot until a shape reaches it**: the variations only recombine the tokens of `OPERANDS`, `TAILS`, `WORDS` and the seeds. A rule on new syntax wants a `SHAPES` entry with it.
- **A statement's indent is checked apart from its width.** The parser proves a statement only if it fits at the deepest indent its place can print at (`Parser::indent_bound`), and few inputs are just the width that shows a bound too small. So each statement's bound, proven or not, is held to the indent its print has, and a layout that indents a body further than the parser counts fails at any width. The printer's indents the depth count has no level for are `Parser::indented`, `Parser::refuse_since` and, for a comment in a head, `Heads`.
- It reads nothing of the Svelte template's expressions, whose parses keep no proof.
- It fails if no input was printed from a proof, since the two formats are then one path.

## Layout-Neutrality Audit (`neutrality_audit`)

```bash
cargo run -p tsv_debug neutrality_audit ../svelte/packages/svelte/src
# Also: --gate (exit 1 on findings; dev-loop convenience), --verbose (the
# owned-vs-ordinary output diff per finding), --limit N, --json.
```

Does a comment's OWNERSHIP ever change tsv's layout? An owned comment must occupy exactly the
page space a same-width ordinary comment does — a layout gate that instead SKIPS owned comments
(asks the to-emit question where it should ask on-page) goes blind, and the comment silently
changes the layout it should have forced. At each glued block-comment position the audit
formats the file with the comment made OWNED (annotation-shaped) and made ORDINARY (plain
filler) at the SAME width — only ownership varies, so any layout difference is a gate reading
ownership. Pure Rust, no sidecar; TS-family files only; defaults to tests/fixtures.

A development / characterization tool, NOT an `npm run check` gate: it needs an
owned/ordinary CONTRAST to detect anything, and under the "every glued block comment is owned"
rule a run passes vacuously — its moment is BEFORE any future ownership-rule change (run it
then, over external corpora).

## Seeded Mutational Fuzzer (`fuzz:audit`)

```bash
cargo run -p tsv_debug fuzz                                    # 2000 iters over tests/fixtures
cargo run -p tsv_debug fuzz --seed 7 --iterations 20000 --evolve --minimize --dump-dir /tmp/fz  # discovery
cargo run -p tsv_debug fuzz --iterations 0 ../corpora/collections/zzz/src       # pristine pass only = an F1 sweep
cargo run -p tsv_debug fuzz --embedded css                     # seeds = every <style> body + the .css files
cargo run -p tsv_debug fuzz --embedded ts tests/fixtures tests/fixtures_strip tests/fixtures_imports  # every <script> body + the TS files
cargo run -p tsv_debug fuzz --packages ../corpora/node_modules  # seeds = every JS, TS, Svelte and CSS file installed packages ship
# Also: --max-mutations N, --limit N, --max-findings N (HARD only), --slow-budget-ms N, --strict, --no-render, --json
```

A dep-free seeded mutational fuzzer (the coverage-trifecta fuzzing leg): a SplitMix64 PRNG +
byte-level mutation operators (plus multi-byte inserts: a unicode span/width stress set —
NBSP/zero-width/BOM/combining/CJK/emoji/CRLF — and a structure-bearing token dictionary aimed at
the parser's ACCEPT paths) over a seed corpus (default tests/fixtures); every valid-UTF-8 mutant
is driven through parse+format+reparse under catch_unwind. Not the differential
(tsv-vs-canonical) leg; pure Rust, no sidecar; `--parser` does not apply (per-file extension).
It asserts three properties nothing else guards on ARBITRARY input:

1. **no panic** — the parser must never crash (prod WASM is panic=abort → a panic is a DoS; the
   corpus profile only catches panics on real code);
2. **format idempotency** (the F1 fixed point);
3. **structural reparse** — reusing roundtrip_audit's compare: the node-population census,
   HARD, ahead of the soft skeleton compare.

Three more legs ride every attempt, over entry points the format leg never reaches:

- **the `locations` wire** — every input the parser accepts is also written through the
  language's `convert_ast_json_bytes_with_locations` (the `--locations` / `{locations: true}`
  wire; the span-only wire the audits read never builds its line table). Property: no panic.
  Its content is `check:loc`'s question, over the fixtures;
- **the type strip** — every TypeScript-family input goes through `tsv_ts::strip` at the
  unset-goal fallback the shipped entry points take. Properties: no panic, and on a strip the
  checks `strip:corpus` makes of its tsv side — the position contract
  (`strip_fixtures::contract_violations`: UTF-16 length, every kept character in place,
  terminators kept) and idempotence (`idempotence_failure`). Then the module goal, the
  one a module loader strips at, since every ES module evaluates as one
  (`strip_fixtures::module_loader_violations`): the combined strip-and-imports walk
  (`strip_and_parse_imports_with`) returns exactly what `strip_with` and
  `parse_imports_with` return apart, a source the module goal strips strips to the
  same code at the unset goal, the output strips again at the module goal to itself (so it
  is still a module), and the output's loading import records — static imports,
  re-exports and `import()`s, type-only statements aside — are the source's, at the same
  UTF-16 starts with the same specifiers, phases and attributes, but for an `import()` the
  strip blanked whole; a static import or re-export blanked whole is a dropped request. That last is what lets a loader read a module's imports from its
  TypeScript and hand the engine the stripped JS, which requests its imports itself; the
  contract alone cannot see it, since a blank is allowed at any offset. A refusal or a
  parse error is a verdict, not a finding;
- **the import records** — every TypeScript-family and Svelte input goes through
  `parse_imports` (TypeScript at the same unset-goal fallback) and the bindings' JSON writer in
  the language's wire coordinates. Properties: no panic, and on a parse the records' own
  contract — sorted by start, each pair disjoint or one nested in the other (a dynamic import in
  another's argument), every span in bounds and on character boundaries, a specifier or
  attributes span inside its record's, and every specifier decoding (the writer's
  `specifier_value`, which panics on one that does not). A parse error is a verdict, not a
  finding;
- **the direct tape** — every input the parser accepts is written through its wire writer's
  tape copy (TypeScript at the goal the unset-goal fallback takes)
  and graded as `check:tape` grades a direct tape: it prints back to the same parse's span-only
  wire, and the transcoder canonicalizes the printback to the wire's tape
  (`tsv_debug::tape::grade_direct_tape`). A difference is a `tape_direct` finding.

All four ride the pristine pass too, so the `fuzz --iterations 0` of `idempotency:sweep` and
`audit:corpus` grades them over real code. Each leg's graded count is floored after the
report: zero inputs written through the `locations` wire, zero stripped (at either goal) when the run had
TypeScript seeds, zero collected by the imports leg when it had TypeScript or Svelte seeds, or
zero direct tapes, fails the run as vacuous. Every TypeScript-family seed is stripped — a `.js`
file and an `--embedded ts` body (a `<script>` without `lang="ts"` included) alike, since the
strip API takes any string and type-free JS strips to itself.

**Seed sets.** `tests/fixtures` holds almost all of its CSS and much of its TypeScript inside
`.svelte` files, so as found it seeds the CSS printer and the standalone TypeScript paths (the
strip among them) from a handful of files. `--embedded css|ts` reseeds the run from every
Svelte seed's `<style>` body (`css`) or instance and module `<script>` bodies (`ts`) — the text
between the tags, each its own seed and stream (`<path>#style`, `#script`, `#module`) — plus the
standalone files of that language; a Svelte seed tsv cannot parse gives no body.

**Installed packages (`--packages`, the `fuzz:packages` task).** A loader that strips `.ts`
inside `node_modules`, where Node refuses to, runs the strip and the import parse over code
written by strangers, so they face adversarial input there. `--packages` seeds the run from
installed package trees: the walk enters `node_modules`, `dist`, `build` and `target`, which
every other corpus walk prunes as dependencies and build output, and prunes only version-control
and hidden directories (`.bin`'s links; it follows symlinked directories). The `fuzz:packages`
task runs it over `../corpora/node_modules`, the corpora checkout's own install, at a fixed
seed: the pristine pass grades every JS, TS, Svelte and CSS file its packages ship as authored, and the mutants walk from there. Not in `check`: it reads a sibling
checkout and its install, which CI has neither of. Deep nesting there is `test:depth`'s
question, which runs the strip and the combined strip-and-imports walk at every depth-limited
shape's limit and one past it, on a thread far smaller than the stack the library asks for.

**Findings.** HARD (exit 1): panic / locations_panic / strip_panic / strip_contract /
imports_panic / imports_contract / tape_panic / tape_direct / unreparseable / node_loss / leaf_value_corruption /
non_idempotent / format_error — always real bugs. A panic is attributed to the leg that was
running — a panic of the idempotence check's second strip is a strip_panic too — and a
strip_contract or imports_contract finding carries the break in its detail line (the imports
leg writes the JSON only for records that keep their contract, so a specifier with no value is
an imports_contract, not a panic of the writer). SOFT (reported, non-fatal):
structural_divergence — the render-model-noisy bucket that needs canonical confirmation
(roundtrip_audit --canonical-all), like roundtrip_audit --gate. `--strict` fails on soft too.

**Deterministic and CORPUS-ADD-STABLE** per `--seed` + corpus: each seed file draws mutants
from its own path-keyed PRNG stream, scheduled round-robin, so a fixture add/remove/rename
changes only that file's mutants (every other stream is byte-identical; a shrunken per-file
budget trims a stream's tail, never rewrites it). The `fuzz:audit` task — three runs at
fixed --seed 0 --iterations 5000: tests/fixtures as found, then `--embedded css` (the
`fuzz:audit:css` task), then `--embedded ts` over tests/fixtures + tests/fixtures_strip +
tests/fixtures_imports (`fuzz:audit:ts`) — is gated in `npm run check`, a cheap standing
tripwire for every property above.

**The debug leg (`fuzz:audit:debug`, also in `check`).** The same three runs with the same
arguments, built under `--profile corpus-debug`: the `corpus` world plus `debug-assertions` and
`overflow-checks`. Every `--profile corpus` audit compiles both out, yet a crate that depends on
tsv and builds in `dev` compiles them in, so a `debug_assert!` that fires on legal input — or an
arithmetic overflow — is a panic in that consumer and invisible to every other gate. The profile
inherits `panic = "unwind"`, so a fired assert is an ordinary caught `panic` finding, reported
with its input and the assert's location by the same capturing panic hook. Same arguments as
the release legs, so a finding here and not there is an assert or an overflow check. It is a
profile of its own, a second build world, because overriding `corpus` itself would rebuild the
one world every `check` audit shares.

**Hangs** can't be caught in-process (the exponential-rebuild class), so two tripwires: every
attempt's input is written to a last-input repro file BEFORE the attempt (path printed at
startup; removed on a clean exit — a killed hung run leaves its exact input on disk), and
attempts over `--slow-budget-ms` (default 2000) are reported, never fatally.

**TWO passes.** Pass 1 drives every seed file AS AUTHORED (unmutated), pass 2 the mutants. The
pristine pass matters because the corpus is the richest source of real, formatter-reachable
inputs — and over tests/fixtures it is the ONLY gate that drives the non-`input.*` fixture
files: the validator claims F1 on `input.*` alone, so `output_prettier.*` / `variant_*` /
`unformatted_*` (all real code) were never themselves formatted twice. A pristine seed's *soft*
verdict does not FAIL the run (the corpus deliberately holds mis-formatted `unformatted_*` files
whose reflow is the point) but IS reported, with paths — over a real-code corpus there are no
such files, so each wants triage, and the seed path is itself the repro (an unmutated file on
disk), so it is listed rather than dumped. HARD verdicts fail.

**Discovery aids** (both opt-in, off in the gate): `--evolve` feeds every mutant that passes
all invariants back into the seed pool (bounded at 2× the initial corpus) so later mutants walk
deeper into the ACCEPTED-input space — the formatter's coverage, since a mutant must parse
before F1/reparse grade anything; `--minimize` ddmin-shrinks each stored HARD finding (greedy
chunk removal while the same outcome reproduces, bounded probes) into a consumable repro before
report/dump.

## F1 Idempotency Sweep (`idempotency:sweep`)

The fuzzer's pristine pass, pointed at the `robustness` corpus view (the WHOLE `../corpora` snapshot — every collection it vendors, placed or not, since the sweep grades an invariant rather than a pinned count — plus the `svelte_styles` harvest cache and the live diff: the files of this machine's working trees of the `own` repos that differ from, or are absent in, the snapshot — `lib/corpus.ts` `corpus_robustness_seeds` / `live_diff_files`) — `format(format(x)) == format(x)` on every real file, plus the pass's four other legs: the `locations` wire of every file tsv parses (no panic), the type strip of every TypeScript-family file (no panic, the position contract, idempotence), the import records of every TypeScript-family and Svelte file (no panic, the records' contract) and the direct tape of every file tsv parses (it prints back to its wire — [the fuzzer's extra legs](#seeded-mutational-fuzzer-fuzzaudit)). NOT in `npm run check`: the corpus is machine-dependent checkouts and the sweep is minutes, not seconds. It is a different risk surface from the fixtures — a formatter can be idempotent on every curated fixture and still reflow a real component on pass 2. Run at conformance cadence, or after any printer change.

```bash
npm run idempotency:sweep
```

Absent corpus checkouts are skipped with a warning (not a failure); builds with
`--profile corpus` because the fuzzer needs catch_unwind.

## The Corpus Bundle (`audit:corpus`)

The standing content-loss / robustness gate over REAL code — the extension-robustness bar that `npm run check`'s fixture-only scope is structurally blind to: `roundtrip_audit --gate` + `comment_audit` + `swallow_audit` + `binding_audit --gate` (real gating; prettier suites report-only) + `authoring_audit` + `paren_audit` + `census_audit` + `fabrication_audit` + `fuzz --iterations 0`, over the `robustness` corpus view (the whole `../corpora` snapshot + the `svelte_styles` cache + the live working trees' diff against the snapshot) + the pinned prettier suites. Pure Rust; absent working trees warn-skip (floor = the whole snapshot). NOT in `npm run check` (machine-dependent corpus, minutes); wired into publish Step 3c alongside conformance:all's SAFETY. Run at conformance/release cadence or after a printer change. See ../benches/js/CLAUDE.md §Gate map.

```bash
npm run audit:corpus
```

**Two of the three as-authored ratchets are legs here; the third cannot be.** `census_audit` and `fabrication_audit` both assert a **zero** — off their default corpus the snapshot is not consulted and `grade_narrowed_strictly` fails every finding, pinned or not — and the corpus currently holds that zero over the whole snapshot, at about the cost of a leg already in the bundle. The census in particular is the leg whose own module doc names external corpora as its discovery arm.

**The two authoring-independence legs are real-code-only, and for one shared reason.** Both
`authoring_audit` and `paren_audit` fail a run on a base-non-idempotent seed — a file whose own
format is not a fixed point is excluded from the authoring analysis (its fixed point is
undefined) but is not a reason to pass — so the pinned prettier suites, which hold a few such
files, are not among their seeds. That F1 question is the bundle's `fuzz --iterations 0` leg,
over the same real seeds.

`width_audit` stays out **structurally**, not by omission: it has no zero to grade against (the sanctioned overruns are everywhere, which is why a narrowed run reports and exits 0 by design). Gating it here would need a second snapshot pinned over this corpus — and the `robustness` view includes the LIVE working trees, so that snapshot would churn with ordinary work: over the svelte + zzz sources alone, 83 of 91 shapes are absent from the committed fixtures snapshot and 25 pinned shapes never fire. That is the re-pin treadmill the format count pins escaped by gating on the pinned `../corpora` snapshot ([gate_counts.md](gate_counts.md)). A real-code width run stays a **triage** command.

## Differential Lexer Harness (`lex_diff`)

```bash
cargo run -p tsv_debug lex_diff ../corpora/collections/zzz/src --golden /tmp/lex.golden --write  # capture golden
cargo run -p tsv_debug lex_diff ../corpora/collections/zzz/src --golden /tmp/lex.golden          # check against it
# Options: --write (capture instead of check), --verbose (first divergent line per file)
```

Snapshots the raw token stream over a corpus and diffs against a golden to prove token-stream
identity (kind, start, end, decoded per token) after a lexer change — stronger than format
byte-identity. Covers the context-free next_token dispatch for the TypeScript family
(.ts/.mts/.cts/.js/.mjs/.cjs, .svelte.ts and .d.ts included — the whole family dispatches to
one lexer) plus .css. Pure Rust, no sidecar.

## Variant Whitespace-Direction Audit (`variants:audit`)

```bash
cargo run -p tsv_debug variant_audit          # audit (exit 1 on any wrong-way variant)
cargo run -p tsv_debug variant_audit --list   # every graded variant + emptied/widened counts,
#                                               then the ungraded (not whitespace-only) ones
# Also: --json
```

The `_compact` / `_spaces` variant names are a matched pair of OPPOSITE claims about one input,
and the pair is the point: compact removes whitespace the formatter normalizes away, spaces adds
it, so between them a fixture is squeezed from both sides. The N rules prove only that a
variant LANDS on input, never which direction it travelled from — and a wrong-way variant (a
`_compact` padding `interface Empty {  }`, a `_spaces` stripping `h1 + p` to `h1+p`) is a
DUPLICATE of its sibling under the other name, the direction it was meant to cover silently
untested. Pure Rust — no sidecar, no formatter run; gated in `npm run check` via the
`variants:audit` task.

**The instrument.** A whitespace-only variant shares its input's non-whitespace
character stream, so the two align on it: at every position the input holds a
whitespace run and the variant holds the run that replaced it. Exact — no lexer,
no removability heuristic. Two events are graded:

- **EMPTIED** — input's run non-empty, variant's empty. `_spaces` must never.
- **WIDENED** — *neither* run contains a newline and the variant's is strictly
  longer. `_compact` must never.

⚠️ **The newline exclusion on WIDENED is load-bearing.** Raw length over-flags: a
`_spaces` variant joining a deeply-indented input replaces `\n\t\t\t` (4 chars)
with `  ` (2) — shorter, yet plainly adding horizontal space. Comparing lengths
only where both sides are newline-free asks the horizontal question in isolation;
the vertical axis is left to EMPTIED, which no re-indentation can trip.

⚠️ **The whitespace class is `is_collapsible_ws_char`, never `is_ascii_whitespace`.**
Here the class decides how the two files ALIGN, so a character wrongly counted as
whitespace shifts one stream against the other and every later gap is graded
against the wrong partner. The narrow class is also conservative: a real
whitespace character treated as content merely splits one gap into two, both
still graded.

**Scope: the bare suffix only.** Graded names are `unformatted_`,
`unformatted_ours_` and `unformatted_prettier_` followed by exactly `compact` or
`spaces`. Each prefix also names the **reference** the gaps align against — the form
the variant must normalize to, which is `input.*` for the first two (N4/N5) and
`output_prettier.*` for `unformatted_prettier_*` (N8). Aligning every prefix against
`input` would grade that one against a form it makes no claim about, and the mismatch
would surface as an alignment failure — i.e. land in the blind spot below rather than
raise an error. A qualified name (`unformatted_unicode_spaces`,
`unformatted_ours_hug_spaced`, `unformatted_ours_tail_weld`,
`unformatted_compactish`) makes a narrower claim than the bare directional one and
is out of scope by construction — the sanctioned home for a variant that must move
whitespace *both* ways because the weld itself is its subject. The
oracle-generated forms (`prettier_variant_compact`, `variant_compact`,
`divergent_variant_compact`, `prettier_intermediate*`) are prettier's own output,
so grading them would put the audit in an argument with the oracle.

**Vacuity.** `check_graded_nonzero` plus a private `VARIANTS_GRADED_MIN` floor —
the shared `FIXTURES_FORMATTED_MIN` counts formatted files, a different
population. The floor catches the partial collapse zero cannot see: a walk that
still finds fixtures but stops recognizing variants (a bucket rename, a prefix
typo, an extension mismatch). Re-pin deliberately when a variant is renamed out of
scope.

⚠️ **Blind spot: the unalignable variants**, a sizable minority of those in
scope. A variant whose non-whitespace stream differs from its reference cannot be
aligned, so it cannot be graded. They are counted, and listed by `--list` / `--json`,
rather than dropped — a silently-excluded class reads as a covered one.

The composition is measured, not assumed: a clear majority differ by exactly a
**trailing comma** before a closer (`}` / `)` / `]` / `>`), then quote flips
(`'x'` → `"x"`), then an added paren or a leading `|`. Only that tail is a *naming*
problem (a whitespace name over a genuinely mixed edit); the trailing-comma class is a
whitespace variant plus one mechanical token `trailingComma: 'none'` deletes, and its
direction is exactly what one wants graded — normalizing a trailing comma before a
closer would recover about half the blind spot. Both that and re-homing the tail are
deliberately outside this gate.

**What it does NOT prove.** Only the direction, never the *extent*: a `_compact`
variant that empties one gap and leaves twenty removable ones passes. Extent is
nonetheless **decidable** — empty one gap, re-format, and see whether it still lands on
the reference — and measuring it is what says why the gate stops short. About 21% of
the non-empty gaps in `_compact` variants are removable that way, but the rest are
mandatory separators, and forcing maximality would delete injection sites
`gaps:audit` / `blanks:audit` / `ignore:audit` enumerate from the seed text
([docs/gap_audit.md](./gap_audit.md)) — a whitespace edit strands the reproducer of a
pinned bug.

⚠️ **One subclass is held at zero by convention rather than by the gate: a HORIZONTAL
gap touching a block comment.** Comment-adjacent gaps measured 59% removable — three times the rest — because gluing is exactly what makes a comment's
binding interesting: `owned_by_node` is *defined* by glue
([docs/comments.md](./comments.md)), so a space-padded comment in a compact variant
exercises nothing its own input does not. Every newline-free one that both formatters
still normalize is glued (all but a small remainder of the horizontal candidates); the rest are
structurally required — tsv refuses the glue (`<div/* c */>` reparses the `/` as a
self-close), or prettier would no longer normalize the glued form back to input
(N3/N10).

**The newline-carrying ones are deliberately left alone**, on the same
reasoning that makes WIDENED horizontal-only above: whether a comment sits on its own
line is *authorship*, not volume — it is what `is_own_line_comment` and
`comment_hugs_next` read — so welding one onto the next line rewrites the authoring
rather than compacting it, and takes a fixture's own explanatory prose down with it.
When adding a `_compact` variant, glue its comments **horizontally** and leave their
lines; a glued form that stops normalizing is the signal to leave that gap, not a
reason to pad the rest.

## Schema Audit (`schema:audit`)

```bash
cargo run -p tsv_debug schema_audit     # audit (exit 1 on any finding, or on nothing graded)
# Also: --table <path> (default crates/tsv_wasm/types/tsv_ast_schema.json), a positional fixture root
```

The AST schema table, `crates/tsv_wasm/types/tsv_ast_schema.json`, is the one description of the
wire JSON: an entry per wire node type, per named variant of one, and per `type`-less object, each
listing its fields in wire order — what each holds, when it is present, its string class — and
the generated `tsv_ast.d.ts` is one reading of it
([crates/tsv_wasm/CLAUDE.md §TS Type Maintenance](../crates/tsv_wasm/CLAUDE.md#ts-type-maintenance)).
This audit holds tsv's writers to the table, and the table to the canonical parser where key order
is the parser's to choose. The wire's key order is tsv's own
([conformance_svelte.md §Key Order](./conformance_svelte.md#key-order)): the fixture gate compares
as values (P2b, P4 — [fixture_overview.md §All Validation Rules](./fixture_overview.md#all-validation-rules)),
so the table is what still pins the order. Pure Rust — no sidecar, no formatter run; gated in
`npm run check` via the `schema:audit` task.

**What it proves**, over BOTH of tsv's wires — the span-only one and the `loc`-bearing one — for
every parseable source document in each fixture directory (inputs and variants, prettier-side
forms included — `loc_wires`' document set, each at the fixture's goal):

- **Every object resolves to an entry.** A typed object by its `type` — a node of the CSS tree
  (below a `StyleSheet` or `StyleSheetFile`, a Svelte `StyleSheet`'s `attributes` aside) by
  its CSS entry, since CSS's `Block` and the JS comment `Block` share a name and nothing else —
  narrowed to the interfaces the parent field's `ts` admits there and to the entries
  whose `positions` name the parent slot, where an entry limits them; a `type`-less object by the
  parent field's `entry`. None is `UNDECLARED`.
- **Every object conforms to one of them**: each key a field of the entry (`EXTRA`), in the field
  order (`ORDER`); each field the entry requires on this wire, in this document's dialect,
  present and each it rules out absent (`PRESENCE` — the dialect is vanilla acorn's in a Svelte
  component Svelte reads as JS (`Root::dialect`, its own `this.ts` rule), but for a
  `<script>` tsv parses as TypeScript by its own label, and it decides
  only the TypeScript-only fields' `vanilla_acorn` claims: the module nodes take one shape in
  both); each value one of the field's kinds, `null` only where
  nullable (`VALUE`), a `loc` carrying `character` only where its field says so; a string true
  to its class (`STRING`) — an `own` one the node's own span of the source, a `slice` one a
  range of the source within the nearest positioned object around it, a `keyword` one among its
  field's `values`. Every candidate that conforms counts as exercised; the findings reported are
  the base entry's where it conforms, else the narrowest conforming variant's, else the
  candidate's with the fewest.
- **The table says nothing the fixtures do not show** (`UNEXERCISED`), as far as an observation
  can say it: every entry is resolved to at least once and every field present on some object;
  in each dialect an object of an acorn entry was met in, a field `optional` there is seen
  absent there, and seen present there too where the table states the dialect apart
  (`vanilla_acorn`) or the other dialect showed it; every flag — nullable, an item hole,
  `character`, each kind and each keyword value a field lists — is met by some value; and a
  `pooled` string is seen at least once that is no range of its enclosing span. The
  attached-comment lists are exempt: the attachment walk reaches essentially every acorn node, so
  an entry carries them as a rule, whether or not a fixture puts a comment there.
- **One key order per type** (`TABLE`): the entries of one `type` — a base and its named
  variants — embed in one total order. And every name a field's `ts` spells resolves to an
  alias or an interface the table declares.
- **Child-bearing order is the canonical parser's.** A key is child-bearing for a type when it
  holds a positioned object (numeric `start` and `end`) or an array holding one, on either
  side, and `leadingComments` / `trailingComments` always are, by name — a `<script>`
  `Program`'s preceding-HTML entry is a positionless `{type, value}`, so content alone would
  miss its list. The audit reads the oracle's own sequences from the committed oracle files
  (`expected.json`, `expected_svelte.json`, each `expected_<stem>.json` pin; the
  `{"error": …}` marker skipped), read in tsv's module dialect (`oracle_dialect` — the oracle's
  `ImportExpression.arguments` is `options`, in its place), cuts them and the table's order for the type to the
  child-bearing keys, and requires the edges together to still sort — `CHILD-ORDER` when they
  don't. This is the order Svelte's `add_comments` and its compiler's visitors walk. An oracle
  type whose child-bearing keys take more than one order on their own fails the run (`ORACLE`)
  rather than being exempted silently; the one exemption, named in the source
  (`SOURCE_ORDERED`), is `Root`'s `module` and `instance`, which Svelte adds as it meets each
  script and tsv writes in the table's order.
- **No duplicate key** in any object on either side (`DUPLICATE`), which a `Value` read or a
  `JSON.parse` would collapse to its last occurrence — why this check lives here; the table's own
  duplicates are `check:ast-schema`'s.

A finding is reported once per distinct message, with the first document that made it and how
many times it was made.

**Exempt by design.**

- **Scalar order** follows the table but is never compared with the oracle's.
- **TypeScript-only children** — the fields the table marks `ts_only`, the keys Svelte's
  `remove_typescript_nodes` deletes before any visitor walks — are left out of the child-bearing
  comparison: their position is tsv's to choose. Comment attachment still walks them, so moving
  one can move an attachment — the `async <T>(…)` arrow's, a cataloged divergence. The set is
  hand-mirrored from Svelte's source; re-read it on an oracle bump.
- **`cooked` strings are not graded per value**: whether one needed decoding is a per-value fact,
  so a cooked string may or may not be a slice. A member's `ts` is not graded either — that is
  `check:ast-types`'.

⚠️ **Blind spots.**

- **Only fixture shapes.** A type, a key sequence or a dialect no fixture document produces is
  never seen, and a child-bearing pair is compared against the oracle only where an oracle file
  holds the type with both keys present; the corpus tools compare as values, key order unseen.
  A dialect claim no document contradicts is unprovable by observation: a field the table makes
  `absent` under vanilla acorn and some other presence under acorn-typescript passes on its
  vanilla side whatever the claim, since vanilla fixtures never show a field a canonical-accepted
  vanilla component cannot hold — the claims state what holds for every input the canonical
  parser accepts, which tsv's permissive parser can exceed. The one TypeScript-only field with no
  vanilla claim, `Identifier.typeAnnotation`, is left open by a tracked over-acceptance fixture
  (`svelte/script/no_lang_typescript_svelte_prettier_divergence`); once that input is rejected, the
  audit's never-present rule forces the claim.
- **Child-bearing is read off the value.** A key that is `null` or an empty array in every
  observed instance is never child-bearing for its type, so its order relative to the children
  goes unchecked against the oracle (the table still fixes it).
- **Variant resolution is by position and shape.** A Svelte-built node whose key set is a subset
  of its acorn namesake's is told apart only where the parent field admits one and not the other
  (or the entry's `positions` exclude the slot); elsewhere the object exercises both, and the
  base entry takes its findings.
- **A `slice` string is placed only within its enclosing span**, not at a specific range: a
  string that happens to recur inside that span passes.
- **A document tsv rejects** is skipped and counted (the fixture gate and `check:loc` own that
  verdict), and a `tsv_rejects.txt` fixture is read for its oracle file alone.

**Vacuity.** A run that grades no document or reads no oracle file refuses to pass.

## Conformance Audit (`conformance:audit`)

```bash
cargo run -p tsv_debug conformance_audit
# Also: --json (machine-readable: {orphans, family, dead_links, missing_backlinks, stray_readmes})
```

Doc/fixture integrity in one fixture walk. Pure Rust (no sidecar); exits non-zero on any finding;
gated in `npm run check`. Five checks:

1. **Orphans** — every divergence-suffixed fixture must be linked in its conformance doc
   (_prettier_divergence → any docs/conformance_prettier*.md, _svelte_divergence →
   docs/conformance_svelte.md or docs/conformance_svelte_ts.md, _svelte_prettier_divergence in
   both). The prettier glob is a hand-listed constant held to it by check 5; the Svelte pair is
   hand-listed with no glob behind it.
2. **Dead links** — every Markdown link (relative path + #anchor) in every Markdown file in the
   repo (walked at run time, so a new doc is gated by existing) must resolve on disk (catches
   renamed/deleted fixtures, wrong ../ depth, stale anchors): docs/*.md, every fixture README,
   root CLAUDE.md / README.md, each crate's CLAUDE.md, the shipped crates/tsv_wasm/README_*.md,
   a container-directory README under tests/fixtures/. The walk shares `tsv format`'s prune
   policy — tsv_discover's safety nets (node_modules, .git, .sl, .hg, .svn, .jj) over
   tsv_ignore's IgnoreStack — so build output and the per-machine *.local.* / *.tmp conventions
   are pruned by the repo's own rules rather than a second copy of them, and a gate can't fail
   over content the repo doesn't have. It stops short of classify_dir: the build-output
   heuristic and the override layer are format-file policy, and .formatignore prunes tests/fixtures/
   — the fixture READMEs are exactly what this must check. Symlinks are skipped (AGENTS.md
   points at CLAUDE.md; following both would report every finding twice). External URLs and
   targets that climb out of the repo (sibling checkouts, machine-dependent) are out of scope.
3. **Missing back-links** — every divergence fixture's README must contain a link resolving to
   a doc that CATALOGS that fixture (check 1's per-doc attribution), not merely to some member
   of the family: across the prettier catalog family "cataloged in D" and "links D" are
   independent facts, so a README could point at the shared frame while its entry lived in a
   language catalog. (A missing README entirely is the validator's D1 rule.)
4. **Stray READMEs** — a non-divergence fixture shouldn't carry a README; exceptions live in the
   in-code ALLOWED_NONDIVERGENCE_READMES allowlist.
5. **Catalog-family drift** — the docs/conformance_prettier*.md on disk must be exactly
   CONFORMANCE_PRETTIER, and the frame's §Catalogs table must index every member. Checks 1+3
   read a hand-listed family while REPORTING the glob, so a catalog the list omits would fail
   only as their findings — its entries as orphans, a README aiming at it as a missing back-link
   — with nothing naming the constant. (The reverse, a listed member absent from disk, is a hard
   error: it would make both checks vacuous.) The index half covers the reader's route —
   CLAUDE.md sends divergence authors to the §Catalogs table, so an unindexed member is
   unreachable that way with every other check green. benches/js/lib/divergence/validation.ts
   reads the same glob off disk rather than keeping its own copy, so only the constant needs the
   manual add.

## Compiler Conformance Audit (`conformance:audit:compiler`)

```bash
cargo run -p tsv_debug compile_conformance_audit
# Also: --json
```

The compiler analog of conformance_audit, deliberately minimal. Pure Rust (no sidecar); exits
non-zero on any finding; gated in `npm run check`.

- **Catalog + back-link.** Any _compiled_divergence-suffixed compile fixture must be cataloged
  in docs/conformance_svelte_compiler.md AND carry a README back-linking it. The catalog is
  expected to stay EMPTY (a safety valve for declining to reproduce a genuine oracle output bug
  — never a tolerance budget), so those two checks inspect nothing today — a tripwire armed for
  the first entry, not a standing gate.
- **Checklist ↔ `Refusal` drift** — the check that holds now, needing no fixture.
  docs/checklist_svelte_compiler.md quotes refusal bucket keys verbatim in its `**Refused**:`
  bullets and claims it maps onto corpus runs; the audit extracts each quoted key and compares
  it against the keys the `Refusal` catalog can actually produce (`Refusal::all_bucket_keys`,
  one representative per variant; backticks are stripped on both sides, since a key may itself
  contain one). Only the DOC-QUOTES-A-NONEXISTENT-KEY direction GATES — that is the claim being
  false where a reader is misled. The reverse (a producible key with no bullet) is REPORT-ONLY:
  a variant covered by a prose paragraph rather than its own bullet is fine, so gating it would
  be born red and would push the doc toward a mechanical key dump. `Refusal::every_variant` (the
  oracle behind that check) is hand-maintained rather than compiler-enforced, but drift is loud:
  a unit test scans the enum's source for the declared variant names and asserts each is present
  (`refusal_buckets.rs`), and `all_bucket_keys_covers_the_catalog` pins the produced key set — a
  missing variant is two named `cargo test` failures, not silence.

## Canonicalizer Audit (`canonicalize:audit`)

```bash
cargo run -p tsv_debug canonicalize_audit                              # default scope (tests/fixtures only)
cargo run -p tsv_debug canonicalize_audit tests/fixtures tests/fixtures_compile  # the check-gate scope
cargo run -p tsv_debug canonicalize_audit ../corpora/collections/zzz/src ../corpora/collections/gro/src  # real-corpus sweep
# Also: --json
```

The canonical reprint (the compile-parity one) at corpus scale: runs it twice per TS/JS file and
buckets. A .js/.mjs/.cjs file goes through canonicalize_js, which reads JS; a .ts/.mts/.cts
file (.svelte.ts included) through a TypeScript parse and the same printer. The buckets —
input-rejected (informational: invalid fixtures, script-goal files), read-error (informational),
NON-IDEMPOTENT
(failure), CORRUPT-OUTPUT / unreparseable reprint (failure; the canonicalizer self-validates by
reparse), COMMENT-LOSS (failure; whitespace-normalized comment text/order before-vs-after — the
bucket the other two are structurally blind to: a swallowed comment leaves valid, idempotent
JS). Pure Rust (no sidecar); exits 1 on any failure. Gated in `npm run check` over
tests/fixtures + tests/fixtures_compile (fast); point it at real corpora for the full sweep.

## Compile-Fixture Validation (`compile:fixtures:validate`)

```bash
npm run compile:fixtures:validate     # also: --list, --json, positional filter patterns
```

**What it proves.** Per fixture:

- **(a) oracle freshness** — `canonicalize_js(oracle(input.svelte))` equals the committed
  `expected_server.js` byte-exact, and the oracle CSS matches `expected.css` (both absent
  counts as a match);
- **(b) ours** — `tsv_svelte_compile::compile` succeeds and its canonicalized JS + CSS equal
  those same expectations (`parity`; a `mismatch` or `error` fails);
- **(c) expected idempotence** — the committed `expected_server.js` is a `canonicalize_js`
  fixed point.

Expectations are always oracle-generated (`compile_fixture_init`), never hand-written, so a
fixture records what Svelte does — declining to reproduce some behavior of it is a
`_compiled_divergence` plus a catalog entry
([conformance:audit:compiler](#compiler-conformance-audit-conformanceauditcompiler)), not an
edit to an expected file.

**Split gating, and the split is the point.** Checks (b) and (c) — plus "`input.svelte`
parses" — need no sidecar, so they also run as `tests/compile_fixtures_tests.rs` in every
`cargo test --workspace`: the offline parity gate inside `npm run check`. Check (a) calls the
canonical compiler through the sidecar, which that test never starts. `npm run conformance`
therefore preflights the full command, and **that is the only place compile-fixture oracle
freshness is graded anywhere.**

**Why that split is load-bearing.** The sidecar-free slice compares tsv's output against the
COMMITTED file — both inside the repo. When the oracle itself moves, neither side moves, so the
slice stays green while the expectations quietly stop describing what Svelte compiles today.
That is the same hole [`pins:audit`](#canonical-pin-agreement-audit-pinsaudit) has from the
other end (a self-consistent pin set says nothing about freshness) — the hole the
lockfile's `esrap` pin closes, after it went live with `npm run check` green (see
`LOCKED_TRANSITIVE` above).

**Blind spots.**

- **Scope is `tests/fixtures_compile`** — a curated tree, so a compile bug in a shape no
  fixture holds is invisible. The corpus-scale arms are `compile:corpus:compare` and the
  validation-suite ratchet ([compile_tooling.md](compile_tooling.md),
  [compile_validation_ratchet.md](compile_validation_ratchet.md)), neither gated in `check`.
- **Parity is canonical-reprint parity, not byte parity.** Both sides are compared after
  `canonicalize_js`, whose bar tolerates a comment-POSITION difference (`compare_canonical`) —
  so a difference the canonicalizer erases is one this cannot see, and the canonicalizer itself
  is guarded separately by [`canonicalize:audit`](#canonicalizer-audit-canonicalizeaudit).

## Strip-Fixture Validation (`strip:fixtures:validate`)

```bash
npm run strip:fixtures:validate            # also: -v, --update, positional filter patterns
npm run strip:fixtures:oracle              # the oracle side (Node; needs bench:install)
```

**What it proves.** Per fixture under `tests/fixtures_strip/`, `tsv_ts::strip` produces the
committed `expected.*` or the refusal in `refusal.txt`; its output has the input's UTF-16
length, keeps every line terminator at its UTF-16 offset, and holds at every other offset the
input's character, a space, or a `;` / `(` / `)` hazard substitution — so every surviving
character keeps its line and UTF-16 column; and stripping the output returns it unchanged,
save where the output's TypeScript re-read parts from its JS: the re-strip may blank a
type-argument list that re-read alone holds (`f(a < b, c        > (d))` re-read as `a<b, c>(d)`),
or refuse a `<` that is a comparison in JS, where the output read as JS strips to itself
(`strip_fixtures::idempotence_failure`, shared with `strip:corpus` and the fuzzer's strip leg).
The expected output itself is held to the same contract and must parse under `tsv_ts::__private::parse` at
module goal — a TypeScript parse, so it shows the output parses, not that it is JS.
The JS-validity guard is the oracle side's: `strip:fixtures:oracle` (and `:update`) parse
every claimed output (derived or reviewed) with oxc-parser in JS mode and fail on any error. File conventions and
the oracle derivation: [tests/fixtures_strip/README.md](../tests/fixtures_strip/README.md).

**Gated as a RATCHET** over `strip_fixtures_known.txt` (keyed `CHECK<TAB>fixture`), which pins
every fixture the strip does not satisfy and is currently empty: a new failure fails, a pinned one that stopped
failing fails, and a broken fixture or a panic is never pinned. A pattern-narrowed run grades
against the snapshot's lines for the fixtures it reached, and `--update` refuses it.

**Split gating.** The parity half needs no oracle and runs as `tests/strip_fixtures_tests.rs`
in every `cargo test`. The oracle half — the expected files still derived from ts-blank-space,
every disagreement with Node's `module.stripTypeScriptTypes` declared in the fixture's
`divergences.txt` — needs Node and `node_modules`, so it is on demand, like `typecheck:js`.
Where ts-blank-space is wrong, an `override ts-blank-space` line makes the claim a
hand-reviewed one: the oracle half validates it (oxc's JS-mode parse, the position contract,
a known refusal kind and span) instead of deriving it, and fails the override once the
derivation agrees. The parity half grades a reviewed claim like any other and checks the
`divergences.txt` syntax.

**Blind spots.** Scope is the curated tree; real code is the [strip corpus
differential](#strip-corpus-differential-stripcorpus)'s, against ts-blank-space alone. The position check allows a space or a `;` / `(` / `)` at any offset, not
only inside a type-only range or at a hazard site, so deleted JS or a misplaced `;` is
caught only by the output comparison. Node is unpinned, so a Node upgrade can move the
oracle half's verdict with no commit here — the run prints the Node version it graded.

## Strip Corpus Differential (`strip:corpus`)

```bash
npm run strip:corpus                       # builds the corpus tsv_debug; :run skips the build
target/corpus/tsv_debug strip <file.ts>    # one file's strip, for triage
```

**What it proves.** Over every `.ts` / `.mts` / `.cts` file (`.svelte.ts` included, declaration
files not) of the `gates` view's snapshot tiers, `tsv_ts::strip` does not panic or reject the
parse; its output keeps the position contract, strips to itself, and parses as a JS
module under oxc-parser in JS mode with semantic errors; and it equals ts-blank-space's output
byte for byte (the fixtures' derivation, `benches/js/lib/strip_oracle.ts`), or both refuse with
the same kind and span. tsv's side is one `tsv_debug strip --stdin` process, which grades the
contract and idempotence; the oracle side is `benches/js/strip_corpus.ts`.

**Scope.** The snapshot tiers because their counts are pinned and they are programs: the view's
Prettier suites are formatter fixtures (redeclarations, grammar errors tsc reports from its
checker), where JS validity and refusal parity say nothing about the strip, and the
`robustness` view's live trees are unpinned. Declaration files are ambient: there is no JS to
strip one to.

**Gating.** Exact counts per collection, `benches/js/lib/strip_corpus_pins.txt` (files graded,
refusals), which `npm run strip:corpus -- --update` rewrites from a passing run. A JS-validity, byte or
refusal disagreement fails unless the script's `ACCEPTED` list names the file and check with the
reason tsv's answer stands; an entry that no longer fires fails too, as does a panic, a contract
or idempotence finding, a tsv parse error, a TypeScript parse diagnostic (ts-blank-space then
grades nothing), an empty corpus, and a snapshot with uncommitted changes. No argument narrows the run: the corpus strips in
seconds, so every run is a full one. A `npm run conformance` leg, beside the corpus gates it
shares `../corpora` and `node_modules` with.

**Blind spots.** One oracle: Node's `module.stripTypeScriptTypes` is unpinned and graded only
over the fixtures. The fixtures' departures from ts-blank-space (the hazards it misses) do not
occur in this corpus, so it grades agreement with ts-blank-space, not those fixes. The position
contract has the fixtures' limit (a blank or a `;` / `(` / `)` is allowed at any offset); the
byte comparison is what catches a misplaced one.

## Import Fixture Self-Check (`imports_self_check_tests`)

```bash
cargo test --test imports_self_check_tests -- --nocapture   # prints the counts it graded
target/corpus/tsv_debug imports <file>                      # one file's records, for triage
```

**What it proves.** Every TypeScript and Svelte fixture under `tests/fixtures/` whose
`expected.json` is the canonical parser's tree of its input is free oracle input for the import
records: the import fixtures' ESTree walk (`tsv_debug`'s `imports_fixtures::oracle_json`, the
rules stated once as `RULES`, reading that tree and never tsv's AST) computes the records from
it, and `parse_imports` on the input — at the fixture's `goal` for TypeScript — must return the
same records and `hasModuleSyntax`. An `expected_<stem>.json` variant pin is graded the same way
against its variant. Pure Rust and sidecar-free, so it runs in every `cargo test`; the curated
import fixtures themselves are [tests/fixtures_imports/](../tests/fixtures_imports/README.md)'s.

**Scope.** Skipped, and counted: CSS; a fixture with `expected_ours.json` (a parser divergence,
whose canonical tree is not of tsv's parse — its variant pins too); a `tsv_rejects.txt` fixture.
A record-free tree still grades `hasModuleSyntax`, so it counts as compared.

**Gating.** Every difference fails, and so does a tree the walk cannot read (a `TS*` node reached
through a key it does not know holds a type, an `assert` clause, a missing field) — never a
skip. Two floors keep it from passing over nothing: trees compared and records compared
(`COMPARED_MIN`, `RECORDS_MIN`).

**Blind spots.** The fixture tree is written for the parser and the formatter, so its records are
whatever its inputs happen to import: most are a few static imports, and the shapes that decide
the rules (namespace bodies, refused subtrees, ambient code, phases) are the import fixtures'.
A rule the walk and the collector get wrong the same way passes both; the corpus differential
against oxc is the independent second reading.

## Import Corpus Differential (`imports:corpus`)

```bash
npm run imports:corpus                     # builds the corpus tsv_debug; :run skips the build
target/corpus/tsv_debug imports <file>     # one file's records, for triage
```

**What it proves.** Over every JS/TS-family file (declaration files and `.svelte.ts` included)
and every `.svelte` component of the `gates` view's snapshot tiers, `parse_imports` does not
panic or reject the parse, and its records agree with oxc-parser's module record on the
projection a dependency graph reads: per record, in source order, the kind, the span, the
decoded specifier and its span, the type-only verdict, the phase and whether an attributes
clause is present (a dynamic import's options span exactly); per file, `hasModuleSyntax`.
tsv's side is one `tsv_debug imports --stdin` process, answering with the JSON a binding
returns; oxc's side is `benches/js/imports_corpus.ts`, which finds a component's scripts with
Svelte's own `parse`.

**The normalizations.** The two models differ by construction, and each difference is named,
reviewed and counted in the run's report (the script's module doc states each): oxc's
specifier span includes the quotes; its dynamic record carries no value (read off oxc's own
`ImportExpression`); its type-only, phase and attribute facts live on its tree, not its
record (a static clause's presence is read off the source, since its tree holds an empty
`with {}` as no clause); a local `export {a}` of an imported `a` is an indirect export in
its record, carrying the import's span — dropped only where an import node starts there, so
any other export entry with a module request that joins no `export … from` node fails the
file; it omits `export {} from 'x'` and `import x = require('y')`; its `hasModuleSyntax`
omits a top-level `await` and counts `export =`, `export as namespace` and `export import`;
and tsv takes type annotations in a JS file, so one oxc refuses as JS it reads again as
TypeScript. Each normalization also runs over a probe source ahead of the corpus, which must
apply it and reconcile the two sides, so a rule the snapshot never reaches still runs; the
type-only, phase and attribute normalizations count only the applications that decide a
case, so their probes prove the decisive one.

**Gating.** Exact counts per collection and language, `benches/js/lib/imports_corpus_pins.txt`
(files graded, records), which `npm run imports:corpus -- --update` rewrites from a passing run. A difference left after
the normalizations, or oxc's parser rejecting a file tsv accepts, fails unless the script's
`ACCEPTED` list names the file and check with the reason tsv's answer stands; an entry that no
longer fires fails too, as do a panic, a tsv parse error, Svelte's parser rejecting a component,
an empty corpus, and a snapshot with uncommitted changes. No argument narrows the run: the corpus runs in seconds, so every run is a
full one. A `npm run conformance` leg, beside `strip:corpus`.

**Blind spots.** oxc leaves out what tsv leaves out — a type-position `import()`, ambient code —
so the gap is shared, not graded. Attribute clause spans are not compared for a static import
(oxc's tree gives the attributes, not the clause). The records of a namespace body are graded
only where oxc has some: its record is top-level by construction, the rule tsv states for static
imports, re-exports and import-equals, and dynamic imports it lists anywhere.
