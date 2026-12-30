# tsv

> precise language tools for TypeScript/JS, CSS, and Svelte in Rust

High-performance Rust parser, a drop-in replacement for Svelte's modern parser (acorn + acorn-typescript), paired with a formatter that took Prettier as its initial guide and still tracks it for the common case — with deliberate, cataloged divergences where tsv's own judgment is more defensible. The formatters are near production-ready, with a long tail of rare bugs; APIs may still change.

**Non-configurable by design** (like `gofmt` and Black) — no config files, CLI flags, or runtime options, ever. The fixed settings, the one carve-out (file *scope*) and why the parse goal is no style setting are in [Configuration](#configuration).

Conventions and standing rules: the [fuz-stack skill](https://docs.fuz.dev/skills/fuz-stack).

```bash
npm run check            # full committed-tree gate: fmt, audits, typecheck, tests, clippy; runs no Deno task
```

What it leaves out is in [Not in `check`](#not-in-check). Most of it reads the committed fixtures, not real code: after a printer change, also run `npm run audit:corpus`, and for Svelte `npm run render:audit -- <paths>`.

**Setup**: Rust, Node (≥ 24.14) and npm. `npm ci` installs the root `node_modules`; `npm ci --prefix crates/tsv_debug/sidecar` installs the fixture oracle `tsv_debug`'s sidecar runs — `cargo test` needs it. The bench and conformance also need `npm run bench:install`. Deno is needed by the bench, `typecheck:js`, `build:pgo` and `branch:report`, not by `check`. `npm run doctor` checks the whole setup in one pass.

## Where to look

- **Changing one language's parser, AST or printer**: read ./crates/tsv_ts/CLAUDE.md, ./crates/tsv_css/CLAUDE.md or ./crates/tsv_svelte/CLAUDE.md; for the doc builder, widths, comment lookups and stores they share, ./crates/tsv_lang/CLAUDE.md
- **Changing an AST node's shape, a crate boundary or a cargo feature**: read ./docs/architecture.md
- **Printing or moving a comment**: read ./docs/comments.md; a `format-ignore` / `prettier-ignore` directive, ./docs/directives.md
- **Whether the output may differ from Prettier's**: read ./docs/conformance_prettier.md, then the language's catalog
- **Whether the AST may differ from Svelte's**: read ./docs/conformance_svelte.md; for a script's AST, ./docs/conformance_svelte_ts.md
- **Whether to reject some invalid code**: read ./docs/conformance_tsc.md §The reject-vs-defer line
- **Which syntax is supported or still to do**: read ./docs/checklist_typescript.md, ./docs/checklist_css.md or ./docs/checklist_svelte.md
- **Creating or fixing a fixture**: read [Test-Driven Development](#development-philosophy-test-driven-development-with-fixtures) and [Fixtures](#fixtures) below
- **An audit fails, or you change one**: read its section in ./docs/audits.md
- **A pinned count moves**: read ./docs/gate_counts.md
- **Working through corpus differences**: read ./docs/workflow_corpus.md; a SAFETY report or a divergence pattern, ./docs/divergence_detector.md; test262 failures, ./docs/workflow_test262.md
- **Changing the CLI, exit codes, file discovery or a depth limit**: read ./docs/cli.md. `crates/tsv_wasm/npm/cli.js` mirrors the native CLI by hand, so a change to one goes in both.
- **Changing which files a walk or an ignore file takes in, or `IgnoreStack`**: read ./crates/tsv_discover/CLAUDE.md for the policy and ./crates/tsv_ignore/CLAUDE.md for the matcher; the JS class of that name is a wrapper written twice, in `tsv_wasm` and `tsv_napi`
- **Changing the type strip or the import records**: read ./docs/strip.md or ./docs/imports.md
- **Changing the binary parse wire**: read ./docs/tape_format.md
- **Changing a binding or an npm package**: read ./crates/tsv_wasm/CLAUDE.md, ./crates/tsv_napi/CLAUDE.md or ./crates/tsv_ffi/CLAUDE.md
- **Measuring or gating a performance change**: read ./docs/performance_method.md; for the instruments, ./docs/performance.md
- **Running or changing the bench, a harvest or a corpus gate**: read ./benches/js/CLAUDE.md; what a published number means, or bumping an oracle's pin, ./docs/benchmarks.md
- **Adding a task, or adding or changing a script in `scripts/`**: read ./docs/tasks.md §Conventions every task body follows; most scripts are an entry in `scripts/roots/` that hands its library in `scripts/` what it may reach
- **The Svelte compiler**: read ./crates/tsv_svelte_compile/CLAUDE.md, and ./docs/compile_tooling.md for its harnesses; whether its output may differ from Svelte's compiler, ./docs/conformance_svelte_compiler.md (expected to stay empty — a safety valve, not a budget)
- **The typechecker**: read ./docs/typechecker.md

What the crates' names hide:

- **`tsv_debug`** is the dev tools and never ships; it is the one crate that runs a Node sidecar.
- **`tsv_svelte_compile`** (a Svelte→JS compiler) and **`tsv_check`** (a from-scratch TypeScript binder + checker) are EXPERIMENTAL and may never ship: no shipped artifact links them, and the parser and formatter are never modified in service of `tsv_check`.
- **`tsv_binding`** is what the three binding crates (`tsv_ffi`, `tsv_napi`, `tsv_wasm`) share, not a fourth binding.

## Releases

Version bumps, publishing, and **`CHANGELOG.md`** are user-owned. Agents make the source/doc/fixture edits and touch `CHANGELOG.md` (including `## Unreleased` and its `<!-- bump: … -->` marker) only when explicitly asked by the user; the user stamps it at release time.

## Priorities

1. **Correctness**: Match Svelte's parser exactly — a drop-in replacement on the default span-only wire (every field but `loc` and `name_loc`; key order is tsv's own, one per node type — ./docs/conformance_svelte.md#key-order); `loc` is opt-in with one definition (acorn-exact for TypeScript, Svelte's `loc` quirks not reproduced — ./docs/architecture.md#loc-lines-one-rule-per-document). The formatter tracks Prettier for the common case, diverges deliberately and catalogs it where more defensible (spec, print width, comment position, its own taste), and fixes numerous Prettier bugs. Fixtures are the source of truth — when tests fail, fix the code; when tsv diverges on purpose, the fixture records it.
2. **Performance**: Pure Rust.

**Spec-first**: Read specs and canonical implementations before implementing. Experiment to verify, not to design.

No new deps without explicit approval.

## Development Philosophy: Test-Driven Development with Fixtures

**ALWAYS use TDD when implementing features or fixing bugs:**

0. **Load context FIRST** — read ./docs/fixture_workflow.md AND ./docs/fixture_naming.md, and
   study 2-3 existing fixtures in the target category (match their README shape). For ANY
   `_prettier_divergence` fixture, also:
   - Read ./docs/conformance_prettier.md (the shared frame — terminology, `◆reason` tags,
     decision framework) **plus the catalog for the language you're touching**, per its §Catalogs
     table: ./docs/conformance_prettier_css.md, ./docs/conformance_prettier_svelte.md,
     ./docs/conformance_prettier_ts.md, ./docs/conformance_prettier_ts_comments.md,
     ./docs/conformance_prettier_ignore.md.
   - The divergence must be sanctioned and **cataloged in the relevant section**: a comment
     divergence under §Comment Position Philosophy in the frame + the §Comment relocation catalog;
     any other in the matching feature section.
   - The fixture's `README.md` MUST link back to that section
     (`See [conformance_prettier_<lang>.md §…](…)`). Linking only the shared frame does **not**
     satisfy an entry that lives in a language catalog (link both). `conformance:audit` gates the
     README ↔ catalog agreement.
1. **Create the fixture FIRST** — `fixture_init` creates `input.svelte` (prettier-formatted) and `expected.json` in one step.
   Use `.svelte` unless the feature is file-level (byte 0: hashbang, BOM). See ./docs/fixture_workflow.md#11-create-directory-and-draft.
2. **Review the input** — read the generated `input.svelte` to verify structure (its formatting is prettier's, so correct for a plain fixture). For a `_prettier_divergence` fixture, edit it by hand to tsv's form and never rerun `fixture_init` on it (./docs/fixture_workflow.md#23-divergence-handling).
3. **See it fail** — `npm run fixtures:validate -- <pattern>` shows the failing diff.
4. **⚠️ APPROVAL GATE — STOP HERE.** Show the failing diff to the user and wait for explicit
   confirmation ("lgtm", "proceed", or feedback) before writing any implementation code.
   **If feedback reworks the fixture (naming, structure, cases), redo steps 1-3 and return here —
   the gate resets on every rework.** The gate is for interactive sessions: an arc (a long-running implementation effort run across sessions), or a run the
   user explicitly made autonomous, proceeds past it and shows the failing diff in its report instead.
5. **Implement the fix.**
6. **Validate** — `npm run fixtures:validate -- <pattern>` passes.

**`long` fixtures**: include BOTH a 100-char case (stays inline) and a 101-char case (breaks), at the exact boundary with the minimum content that triggers it. Iterate `fixture_init --force` and read the widths from its output — never estimate manually.

**Never write code before creating the fixture** — it defines what "correct" means. **Failing fixtures are expected** — never delete one to make tests pass; it is a known bug waiting to be fixed.

## Fixtures

References: ./docs/fixture_workflow.md (creation), ./docs/fixture_overview.md (validation, troubleshooting), ./docs/fixture_naming.md (naming).

### Fixture Protection Rules

**Sources of truth**: Prettier and Svelte's parser. Fixtures record what these tools produce.

**When a fixture test fails:**

1. **Verify the fixture** against the sources of truth:

   ```bash
   cargo run -p tsv_debug compare <fixture>/input.svelte          # vs prettier
   cargo run -p tsv_debug canonical_parse <fixture>/input.svelte  # vs Svelte's AST (raw: carries the oracle's `loc`, which expected.json strips)
   ```

2. **Fixture matches prettier/Svelte** → the fixture is correct; fix our code to match.
3. **Fixture doesn't match** → in a `_prettier_divergence` or `_svelte_divergence` fixture the difference is the claim: read its README. Otherwise it may be outdated: `npm run fixtures:update -- <pattern>`. Which files can go stale, and how to tell: ./docs/fixture_overview.md §Troubleshooting.

**CRITICAL: Never modify fixtures to work around our bugs.** Fix the code, not the fixture. Prohibited without verifying against the sources of truth: modifying `input.svelte` to avoid edge cases, removing `unformatted_*` cases, changing `expected.json` to match incorrect output, any fixture change that hides a bug.

**Editing whitespace in a fixture can fail an injection audit** (`gaps:audit`, `blanks:audit`, `ignore:audit`) or `fabrication:audit` as STALE, since the edit removed a pinned bug's only reproducer. Restore the shape, never re-pin (./docs/audits.md §Overview).

**When our formatter differs from prettier:**

- Default: for cosmetic or ambiguous differences, match prettier — but a mismatch is a question, not automatically a bug. Diverge when there's a defensible reason, recorded in a `_prettier_divergence`
- Spec precedence: when the spec defines a canonical form prettier doesn't emit, follow the spec — document with spec refs
- Comment position: when prettier moves comments, preserve the user's placement. See ./docs/conformance_prettier.md#comment-position-philosophy
- Other defensible tsv-native choices (print width as a hard limit, a clearly better layout) are legitimate too — sanction them deliberately, never to hide a bug
- `_prettier_divergence` suffix: deliberate, documented differences only. Requires a README that **links back to its `conformance_prettier*.md` section** and a matching catalog entry there

**Core Invariant**: Input file **always formats to itself** (idempotent) — the one deliberate opt-out is a `tsv_rejects.txt` fixture, whose input tsv *rejects* (the canonical parser accepts), so F1 doesn't apply (see F7/S20).

**Directory Hierarchy**: Each fixture directory has either an input file (fixture) or subdirectories (container), not both, not neither — and a container holds no files but an optional README.md.

**Organization**: by feature. Comment fixtures belong with the feature they test (e.g., `calls/chained/*_comment`); `syntax/comments/` only for basic comment syntax, universal formatting rules, and cross-cutting edge cases.

**Input File Types:**

- `input.svelte` (preferred) — tests code embedded in Svelte context
- `input.ts` (rare) — only for byte-0 file-level features (hashbang, BOM) or constructs prettier formats differently between contexts (arrow type parameters: `<T>` in `.ts`, `<T,>` in Svelte). TS-only _syntax_ (`import =`, `export =`, types, decorators, `declare`) still uses `.svelte` with `lang="ts"`
- `input.css` (rare) — only for file-level CSS features (e.g., BOM at byte 0)
- `input.svelte.ts` (runes) — Svelte rune modules (`$state`, `$derived`, etc.)

**Unformatted variant rules:** same content structure as input, usually only whitespace differing; the **bare** `_compact` / `_spaces` names claim exactly that, in one direction (gated by `npm run variants:audit`; ./docs/fixture_naming.md#standard-variant-names). A variant that also flips a *token* prettier normalizes away (a trailing comma, quote style, `<br>` for `<br />`) takes a name that says so (`unformatted_no_self_closing`, `unformatted_with_closing_tag`); some bare-named variants don't follow this, and the audit reports them as ungraded. Both formatters must normalize to exactly match input; `unformatted_ours_*` is for a form only tsv normalizes, in a `_prettier_divergence` fixture.

**Fixture files and pattern selection:** `input.*` + `expected.json` at minimum; every optional sibling makes a precise, validated claim. Which file fits which case: ./docs/fixture_overview.md §Pattern Selection; the F/S/R/D/P/N rules cited here and in validation errors: its §All Validation Rules. An `audit_signature*.txt` is auto-generated, the marker of last resort: `fixtures:update:formatted` decides, never hand-written. An `input_invalid_*` file must fail BOTH parsers, one syntax error per file.

## Commands

Tasks live in `package.json` (`npm run <name> -- <flags>`) and, for the few whose body runs Deno (the bench's Deno row, `typecheck:js:deno`), `deno.json` (`deno task <name> <flags>`). A task's scope and rationale: ./docs/tasks.md, keyed by name, and ./docs/audits.md for an audit — read a task's section before changing it.

```bash
npm run test             # cargo test
cargo test --workspace strict_reserved_words_are_binding_names  # one test by name
cargo test --workspace --test fixtures_tests           # fixture validation tests
cargo test --workspace --test cli_tests                # CLI integration tests
npm run test:node        # vitest over scripts/ and the bench core's `_test.ts` suites
npm run entities:update  # regenerate tsv_html's committed entity table from its entities.json (a unit test fails on a stale table)
npm run help:update      # regenerate cli.js's help region from crates/tsv_cli/help/*.txt (a cli_tests test fails on a stale one)
npm run install-cli      # build the release CLI and install it to ~/.local/bin/tsv (the local daily driver)
cargo fmt                # Rust
tsv format .             # the repo's own TS/JS — tsv formats itself (`--check` in the gate)
```

`cargo fmt` (Rust) and `tsv format` (TS/JS) are the repo's ONLY autoformatters and partition it; markdown and JSON are hand-maintained. **Never run `deno fmt` or `prettier` on the repo** — tsv ships no config for them, so they'd churn every file (the prettier oracles pass options inline). `tsv format` on a directory is safe: the root `.formatignore` prunes tests/fixtures/, tests/fixtures_compile/, tests/fixtures_strip/ and tests/fixtures_imports/ (deliberately not format fixed points), and a file named under them is skipped too.

### CLI Usage - Parse, Format & Strip

`--content`/`--stdin` require `--parser svelte|typescript|css` for `parse` and `format`; a path's parser comes from its extension (`.js`/`.mjs`/`.cjs` are read as JS; JSX/TSX is out of scope), and `--parser typescript` reads the other two inputs as TypeScript, or as JS with `--dialect js`. `format` writes paths **in place** and prints changed paths; `--content`/`--stdin` print to stdout.

```bash
cargo run -p tsv_cli parse file.ts                                       # compact JSON (--pretty: formatted)
cargo run -p tsv_cli parse file.ts --locations                           # add per-node loc (the default wire is span-only)
cargo run -p tsv_cli parse --content '<div>x</div>' --parser svelte      # parse string (preferred for agents over --stdin)
cargo run -p tsv_cli format file.svelte src/lib                          # format files/dirs in place
cargo run -p tsv_cli format --check src/lib                              # list would-change files, exit 1 (CI)
cargo run -p tsv_cli format --content '<div>x</div>' --parser svelte     # format string to stdout
cargo run -p tsv_cli strip file.ts                                       # TypeScript to JS on stdout, positions kept
```

### Fixtures (Rust + Node-based)

All `fixtures:*` tasks accept positional patterns — each a case-insensitive substring of the fixture's path, multiple = OR; `fixtures:validate` and `fixtures:update:parsed` also take `--list`, and `fixtures:validate` `--prettier-only` (skips our parser/formatter — use it during fixture design).

```bash
npm run fixtures:init -- <dir>       # create/reinit a fixture (= `tsv_debug fixture_init`, under Debug Tooling)
npm run fixtures:validate            # validate
npm run fixtures:update              # regenerate the expected*.json files + prettier's claim files from the sources of truth — ONLY after
#                                      creating a fixture, editing its input by hand, or an upstream (Svelte/prettier) change, never to "fix" a failing test
npm run fixtures:update:parsed       # the expected*.json files only
npm run fixtures:update:formatted    # prettier's claim files only (output_prettier.*, its intermediates, the audit signatures)
npm run fixtures:audit               # audit _prettier_divergence fixtures (diagnostic; --all for every fixture)
npm run fixtures:ts-audit            # which input.ts fixtures need .ts vs could be .svelte (formatting-safe only, not a mandate)
npm run compile:fixtures:init        # create/reinit a compile fixture (oracle-compiles + canonicalizes; tests/fixtures_compile)
npm run strip:fixtures:validate      # tsv_ts::strip vs tests/fixtures_strip; known failures pinned in a ratchet (`:update`
#                                      re-pins). tests/fixtures_strip/README.md
npm run strip:fixtures:update        # regenerate expectations from ts-blank-space, cross-checked against Node's
#                                      module.stripTypeScriptTypes (`strip:fixtures:oracle` re-checks)
npm run imports:fixtures:update      # regenerate every expected.json from the canonical parsers' trees (tsv's own, where oracle.txt marks the
#                                      fixture). tests/fixtures_imports/README.md
```

**Standing audit gates** — ./docs/audits.md is the full reference: its §Overview table maps every audit to its task, what it catches and where it gates, and each has a section on what it proves, its blind spots and its flags. Read that section before running or modifying an audit.

### Not in `check`

- **Needs `npm run bench:install`** (CI installs none of it): `typecheck:js`, `test:node:canonical`, `strip:fixtures:oracle`, `strip:fixtures:update`, `wire:audit`, as do `typecheck:packages` and most corpus tasks below
- **Grades a built binding or a staged package**: `typecheck:packages`, `test:npm`, `test:npm:parse`, `test:npm:all`, `test:napi`, `test:napi:npm`, `test:bun`, `test:depth:napi`, `test:depth:wasm`, `validate:artifacts`, `validate:napi`, `engines:audit`
- **Grades oracle freshness**: `compile:fixtures:validate` and `imports:fixtures:validate`; `check` grades tsv against those trees' committed files alone
- **Reads a sibling checkout or real code**: `conformance`, `conformance:all` and their legs (`conformance:svelte-fixtures`, `conformance:ts-fixtures`, `conformance:ts-repo`, `conformance:test262`, `corpus:compare:format`, `corpus:compare:parse`, `strip:corpus`, `imports:corpus`, `tape:corpus`, `render:audit`, `pins:audit:checkouts`), the typechecker's `conformance:tsc-*`, `audit:corpus`, `idempotency:sweep`, `fuzz:packages`, `compile:corpus:compare`, `compile:via-tsv`, `css:over-acceptance`, `ts-repo:over-acceptance`, and `compile:validation` (⚠️ always a separate invocation from `compile:corpus:compare`)
- **⚠️ RED BY DESIGN**, each a work list, so a failure is no regression: `compile:fuzz`, `wire:audit:terminators`, `divergence:audit`, and a bare `tsv_debug test262` (its gate is `conformance:test262`)
- **Measures time or compares two refs**: every `bench*` task, `tape:bench`, `transfer:split`, `perf:ab`, `perf:gate`, `branch:report`
- **Needs the network**: `publish:crates`, `publish:crates:package`, and `pins:lock` (regenerates the sidecar lock after a pin bump; not a gate)

`roundtrip:audit:prettier` and `discovery:audit` are in `check` but skip, with a warning, without `../prettier` and `../corpora`.

### JS Bindings

Three binding crates:

- `tsv_ffi` (C ABI) — any FFI (Deno, Python, etc.)
- `tsv_wasm` (wasm-bindgen) — browser, Node, Bun (a `deno` target for the bench's Deno row alone); format / parse / all variants via cargo features (the three npm packages under [Publishing](#publishing))
- `tsv_napi` (napi-rs) — Node.js / Bun native addon

`tsv_wasm` and `tsv_napi` carry the `strip` and `imports` features in their default sets; `tsv_ffi` has neither.

```bash
npm run build:ffi                    # C FFI, full → target/release/libtsv_ffi.so
npm run build:ffi:format             # C FFI, format-only (size only) → target/ffi-format/release/ (also :parse; :all builds all three)
npm run build:napi                   # N-API addon (napi profile) → target/napi/
npm run build:napi:corpus            # N-API addon (corpus profile: unwind, no LTO) → target/corpus/, for tools that grade under Node
npm run build:napi:packages          # + staged npm packages (loader + host platform pkg) → crates/tsv_napi/pkg/
npm run build:pgo                    # the PROFILE-GUIDED pair the platform packages ship (CLI + addon), trained, gated and
#                                      staged where build:napi:packages stages the plain pair (scripts/pgo/pgo.ts; .pgo/)
npm run build:wasm:deno              # deno WASM, format-only → crates/tsv_wasm/pkg/format/deno/ (also :parse:deno, :all:deno)
npm run build:npm:format             # publishable npm package → crates/tsv_wasm/pkg/format/npm/ (also :parse; :all adds the tsv bin)
```

Build with these tasks, not a bare `cargo build` or `wasm-pack build`: the `build:ffi*` and `build:napi*` ones also stamp their artifact for the `:run` freshness guards, which refuse one whose date reads as stale (./docs/tasks.md §`build:stamped`). The wasm builds need `wasm-pack`.

### Publishing

Version bumps and every publish are the user's ([Releases](#releases)). All published packages and crates move together at `Cargo.toml` `[workspace.package] version` (read directly by `wasm-pack`); the root `package.json` is private and carries no version; no changesets.

```bash
npm run release                          # dry-run: validate everything, no mutation (`--wetrun` is the user's)
npm run publish:crates                   # dry run: registry read, semver-checks, cargo publish --dry-run (it has no `--wetrun`)
```

Every npm package publishes **only** through the tag-triggered `.github/workflows/release.yml` (./docs/tasks.md §`publish:npm`):

- `@fuzdev/tsv-format-wasm` — format only
- `@fuzdev/tsv-parse-wasm` — parse only
- `@fuzdev/tsv-wasm` — both, plus the type strip, the import records and the `tsv` bin
- `@fuzdev/tsv` — the native one: a loader + the `@fuzdev/tsv-<triple>` platform packages, each holding the N-API addon and the real `tsv` binary

**Naming.** Every npm name tsv publishes is kebab-case (`@fuzdev/tsv-wasm`, `@fuzdev/tsv-<triple>`); Rust crates stay snake_case. The rule and its reasons: ./crates/tsv_wasm/CLAUDE.md §Package Naming.

**Size bounds**: `scripts/validate_artifacts.ts` holds deliberately tight (~±8%) wasm size bounds — a legitimate binary size change fails the publish until the constants are updated, keeping size moves visible and intentional.

**TS type maintenance**: the wire is described once, in the AST schema table `crates/tsv_wasm/types/tsv_ast_schema.json` (every node type and named variant, its fields in wire order); `tsv_ast.d.ts` is GENERATED from it — a change to the wire JSON a writer emits (`crates/tsv_*/src/ast/convert/write*`) edits the table, then `npm run ast-schema:update`. The table's vocabulary, the checklist, the Svelte-built-node and comment-attachment rules: ./crates/tsv_wasm/CLAUDE.md §TS Type Maintenance.

#### crates.io

The members with a `[package.metadata.docs.rs]` table — `tsv_lang`, `tsv_html`, `tsv_ignore`, `tsv_discover`, `tsv_ts`, `tsv_css`, `tsv_svelte`, `tsv_cli` (`scripts/docsrs_crates.ts`, the set every crate gate shares; each other member is `publish = false`) — publish to crates.io at the workspace version, siblings pinned `=x.y.z`, by the same workflow. `npm run publish:crates` is **only ever a dry run**: each crate refuses a token, so there is no local publish. The flow, the public-API gate and recovery from a broken release: ./docs/tasks.md §`publish:crates`.

### Corpus Comparison

The gates compare formatting against Prettier, and parse output against the canonical parsers, on real code: the pinned `../corpora` snapshot. A full run holds every count to a committed pin; re-pin only on purpose (./docs/gate_counts.md).

```bash
npm run corpus:compare:format -- ../some-project # one project, or --all for the gates corpus (../corpora + prettier suites)
npm run corpus:compare:parse -- --all  # deep-diff parse ASTs vs acorn-typescript/svelte/parseCss
npm run conformance:test262            # tsv's JS parser vs test262 POSITIVES; negatives (the deferred early errors) are reported, not gated
npm run conformance:all                # the full drop-in gate = `conformance` + `conformance:test262` — what publish Step 3b runs
```

A `corpus:compare:format` SAFETY hit is self-verified in-run, so treat it as real; a caught **panic** hard-fails either corpus tool on every run.

### Benchmarks

Every number is machine-relative, so a timed run needs a quiet machine. Full runs overwrite the committed results under `benches/js/results/`; publish to tsv.fuz.dev with `npm run update-benchmarks` in ../tsv.fuz.dev.

```bash
npm run bench:install   # one-time: the harness's npm deps (re-run after a dep bump or a plain `npm install`)
deno task smoke         # fast sanity check that every formatter+parser produces output (also smoke:node / smoke:bun)
npm run bench           # full refresh = bench:perf + bench:conformance + a closing bench:compose (needs Node, Deno and Bun)
npm run perf:ab -- <base-ref> [<cand-ref>]  # tsv against itself, per language; cand defaults to the working tree
```

## Configuration

**Non-configurable by design.** Formatting options are fixed — no config files, CLI flags, or runtime options, ever. Everything matches Prettier's defaults (e.g. tabWidth=2) except:

- `printWidth` (100) — wider than Prettier's 80
- `useTabs` (true), `singleQuote` (true)
- `trailingComma` ('none') — no trailing comma even when a list breaks; with useTabs + singleQuote this matches the Svelte project's own `.prettierrc`

**`--source-type` is a grammar input, not a style setting** — it names which grammar symbol the parse starts from (ecma262's `ParseScript` / `ParseModule` are two entry points, not two styles). Leaving it unset is not a *default style* either: in `format`, an unnamed goal parses at Module and retries at Script only on failure (a `.mjs`/`.mts` path is always a module, with no retry), so every valid script formats unconfigured and no module-valid file's output moves (./docs/cli.md §`--source-type` is a grammar input, not a style setting). `--dialect js|ts` is one too: it names the language a JS/TS source is read in, a path's extension otherwise.

**The one carve-out is file *scope*, not style**: inside a git repo discovery honors `.gitignore`, `.formatignore` and `.prettierignore`, outside one `.formatignore` alone. The rules and their edge cases: ./docs/cli.md §Multi-File Formatting. The matcher is the `tsv_ignore` crate and the prune decision is `tsv_discover`, which the native CLI, the JS CLI, the VS Code extension and `@fuzdev/tsv` all call, so every surface agrees by construction: change a rule there, never in one surface.

**Measuring line widths**: `cargo run -p tsv_debug line_width <file>` — never `wc -c` (bytes, not visual chars; a tab is 1 byte, 2 visual chars).

### Internal Configuration (Rust Library Only)

No runtime configuration. Print width / tab width / indent are compile-time `pub const`s in `tsv_lang::config` (`PRINT_WIDTH`, `TAB_WIDTH`, `INDENT`), read directly by the renderer, never threaded through signatures.

One type carries per-input *state* (not configuration), threaded only where it varies: `tsv_lang::EmbedContext`, the embedding state for nested TypeScript formatting — read at doc build, never by the renderer. Its fields and their readers: ./crates/tsv_lang/CLAUDE.md §Config Types.

TypeScript formatting is identical for standalone `.ts` and Svelte-embedded TS: one printer builds the same doc for both.

## Debug Tooling

**tsv_debug** reaches the JS tools (prettier, Svelte parser and compiler, acorn) through a sidecar, Node processes running `crates/tsv_debug/sidecar/sidecar.ts`. A `tsv_debug` binary runs the sidecar from the source tree it was built from, so it needs that tree's `npm ci --prefix crates/tsv_debug/sidecar` and a real Node first on `PATH`. Verify with `cargo run -p tsv_debug check`.

These are the commands for looking at a formatting or parsing question; `cargo run -p tsv_debug -- --help` lists the rest, but the audits that need instrumentation (such as `gap_audit`) only with `--features _internal_audits`. All but `fixture_init` take a file path (parser from its extension), or `--content <string>` / `--stdin` with `--parser <svelte|typescript|css>` (`line_width` takes no `--parser`).

```bash
# compare - diff our formatter vs prettier (line widths right-aligned on changed lines)
cargo run -p tsv_debug compare file.svelte
# Options: --verbose/-v (full input/ours/prettier), --quiet, --color <auto|always|never>, --json
# "Outputs match" = ours(input) == prettier(input), NOT input stability; a match on a non-format-stable
# input adds a note + input-vs-formatted diff (F1 fails on such an input)

# ast_diff - verify semantic equivalence
cargo run -p tsv_debug ast_diff input.svelte                         # round-trip: parse → format → parse → compare
cargo run -p tsv_debug ast_diff input.svelte output_prettier.svelte  # compare two files' ASTs
cargo run -p tsv_debug ast_diff --render input.svelte                # render-aware: collapse/trim template whitespace per
#   Svelte 5 first, so render-equivalent forms match; real content / <pre> / presence-of-space changes still differ

cargo run -p tsv_debug canonical_parse file.svelte    # parse with the canonical parsers (Svelte, acorn+typescript, parseCss)
cargo run -p tsv_debug format_prettier file.svelte    # format using prettier (line widths by default; --no-line-widths)
cargo run -p tsv_debug line_width file.svelte         # visual line widths (pure Rust; --line N for one line with preview, --json)

# fixture_init - create/reinit a fixture (formats through prettier + generates expected.json)
cargo run -p tsv_debug fixture_init <dir> --content '<code>'   # or --stdin; bare = reformat the existing input file
# Also: --parser <svelte|typescript|css|svelte-ts> (aliases ts, svelte.ts), --force, --goal <script|module>
# (.ts/.svelte.ts only: writes the `goal` marker + generates expected.json at that acorn sourceType; omitted keeps
# the directory's existing marker)
```

## Architectural Notes

### Closed Scope, Open Convention

tsv ships a closed language set (TypeScript, CSS, Svelte) but is open by convention **at the Rust source/crate level**: each language crate (`tsv_ts`, `tsv_css`, `tsv_svelte`) is self-contained — owns its internal AST, parser, formatter, and convert layer — and exposes the same free-function API (`parse_to_json()`, `parse_to_json_with()`, `format()`). What sibling crates need beneath that lives in a hidden `__private` module, not public API.

Cross-language coupling exists only where languages integrate — `tsv_svelte` depends on `tsv_ts` (for `Expression`) and `tsv_css` (for `StyleSheet`). Don't invert this: no central public-AST crate, no `Language` trait, no enum dispatch, no workspace-level language registry. ./docs/architecture.md#closed-scope-open-convention.

### Strictness: Module Strict, Script by Directive

**Strictness is a property of the source text, read as the spec defines it**: Module code is always strict, Script code strict iff its directive prologue holds a `"use strict"`, and the goal (`tsv_ts::Goal`, default `Module`) is an orthogonal axis coupled only by Module ⟹ strict; `format` and the type strip read an unset goal as Module-then-Script fallback, `parse` never does. The parser is **deliberately permissive** — it defers static-semantic early errors, and **tsc**, not acorn-typescript or Prettier, is the oracle for what is an error (the spec's own layering outranking it where ECMAScript defines the construct). Full statement — the three rules that move with strictness, Annex B, the goal gates, the fallback's error attribution: [docs/conformance_test262.md §Design Decision: Module Strict, Script by Directive, Annex B Out](docs/conformance_test262.md#design-decision-module-strict-script-by-directive-annex-b-out); the reject-vs-defer line: [docs/conformance_tsc.md §The reject-vs-defer line](docs/conformance_tsc.md#the-reject-vs-defer-line).

### Line Terminators: parse preserves, format folds

Rationale and the full rules: ./docs/architecture.md#line-terminators-parse-takes-the-authors-bytes-format-folds-first and ./docs/architecture.md#loc-lines-one-rule-per-document.

**`parse` never rewrites its input** — its byte offsets are a drop-in contract with acorn / Svelte / `parseCss` over the author's bytes. **Every parse-then-format entry point folds `<CR>` / `<CR><LF>` to `<LF>` before parsing** (`tsv_lang::printing::normalize_carriage_returns` — each language crate's `format` and `Formatter`, each binding's format export, `canonicalize_js`), so output is LF-only even in regions copied verbatim. Fold ahead of the parse, never on the finished string: several printer sites split lines on `'\n'` alone, and a late fold makes the same document format two ways on two passes. `<LS>` / `<PS>` are deliberately NOT folded. The one `<CR>` whose fold would change meaning — a lone one with comment text after it inside a Svelte in-tag `//` comment, which Svelte ends at `\n` alone — is **refused**.

A leading **BOM** is the one input `parse` reads two ways, emitting positions as each wire's canonical parser does (`tsv_lang::LeadingBom`), and **`loc` has one definition** — one line rule per document, a superset of Svelte's wire with none of its quirks.

### Language-Level concerns (classification)

HTML knowledge lives in two places, split by whose answer it is. `tsv_html` (published) holds HTML spec data and the spec's answers — today the named character references table — and its long-term target is a spec-faithful HTML library. The Svelte- and prettier-plugin-svelte-shaped answers (block / void elements, the whitespace rules, Svelte's auto-close table and tag-name class, its character-reference decoder) are private to `tsv_svelte` (`crates/tsv_svelte/src/html/`), and never go in `tsv_html`.

### AST Architecture: Internal AST vs Wire JSON

Drop-in replacement for the canonical parsers' **public JSON AST** (acorn / acorn-typescript / Svelte / `parseCss`), NOT their internal implementation.

- **Internal AST**: clean, semantic representation (decoded strings, normalized values) — what every tool (formatter, linter, …) builds on.
- **Wire JSON**: the parse product. The per-language writers (`ast/convert/write*`) emit it **directly from the internal AST in a single walk**, applying each acorn/`parseCss`/Svelte quirk at emission time — never materializing a typed public-AST Rust layer. The wire shape *is* the contract, stated by the AST schema table `crates/tsv_wasm/types/tsv_ast_schema.json` and the `tsv_ast.d.ts` generated from it ([Publishing](#publishing)).

Worked example + full design: ./docs/architecture.md §Two-AST Design.

**Key Rules**:

- The internal AST lives in per-document stores: typed ids, `Copy` rows read through a one-word view. The model, working with the stores and the shape-change checklist: ./docs/architecture.md §Nested AST in Stores
- Raw strings NEVER duplicated in the internal AST (extract via `source[span.range()]`)
- The internal AST is NEVER the wire output — the writer hand-emits the wire JSON
- Positions are `usize` in a lexer or parser and `u32` in a `Span` or `Token`: convert at boundaries only, and prefer `span.text(source)` / `span.range()` over manual casts

### Comment Handling: Detached Model

Comments live **separately from AST nodes**, in a flat `Comment` list at the root, and the printer finds them by span position. Glued block comments are **owned** — printed by the node they're bound to — and **ownership is a fact about who PRINTS a comment, never about whether it EXISTS**: every lookup names its axis (**to emit**, **on page**, **in source**); a **zero-comment fast gate** is an **on-page** question, a **blank-line scan** an **in-source** one (`blank_scan_start` / `blank_scan_end`). Five hazards, all of which have bitten: (1) an owned comment nothing prints is DROPPED — a reassembling or freezing builder claims on its own seam; (2) layout gates read the gap **on page**, never the node; (3) a lifted region double-prints (only a `//` shows it); (4) a builder that emits only its children's docs drops every gap comment, no ownership needed; (5) a blank scan across an owned comment fabricates a blank that only a prettier `compare` sees.

**⚠️ Read ./docs/comments.md before touching comment handling in any printer** — the ownership doctrine and its suppressions, the hazards in full with their guards, the merged view of byte-adjacent block comments, and the one emitter per question (leading / trailing / dangling runs, deferred runs, the element-comma and statement-gap seams, the delimiter line, the left-spine shell run) — never hand-roll a copy.

**Comment position is preserved by default — but the rule is principled, not absolute** (tsv's largest category of deliberate Prettier divergence). Preserve when the position carries authorship signal or relocating would lose information; trail a same-line `//` past a *pure separator* (`A // c⏎, B` → `A, // c`) only when that is lossless and the position carries no signal — a deliberate carve-out, not a gap to close. When a fix changes comment handling, default to preserving position; match Prettier only when trailing is lossless and the position carries no signal — otherwise add a `_prettier_divergence` fixture. Principles and the carve-out: ./docs/conformance_prettier.md §Comment Position Philosophy; the catalog: ./docs/conformance_prettier_ts_comments.md §Comment relocation.

A `//` glued to an opening delimiter keeps that line at every delimiter, one rule with two emitters (./docs/comments.md §The delimiter-line question).

## Dependencies

### Rust Crates (minimal deps)

The shipped language/foundation crates' external deps (`tsv_cli` adds only `argh`; dev tooling adds `tokio`, `futures-util`, `serde` with `derive`, `similar`, `tempfile`, `thiserror` and `bumpalo`; `tsv_wasm` adds `wasm-bindgen`/`js-sys`):

- `zmij` — the wire writer's non-integral `f64` digits, the formatter `serde_json` itself calls
- `serde_json` — the tests' oracle, the dev tooling's reader and `tsv_ffi`'s error payloads, **never a normal or build dependency of a crate meant for publishing** (`npm run deps:audit` gates it; why: ./docs/audits.md §Published-Graph Dependency Audit)
- `smallvec` — stack-allocated vectors (printers + `tsv_check`)
- `unicode-ident` / `unicode-segmentation` / `unicode-width` — XID identifiers, grapheme clustering, display width (CJK, zero-width)
- `talc` — WASM global allocator (`tsv_wasm`, wasm32-only target dep), replacing dlmalloc (./docs/architecture.md §Allocation & Memory)
- `napi` / `napi-derive` / `napi-build` — N-API bindings for `tsv_napi`

**Suppress a lint with `#[expect]`, never `#[allow]`** — `expect` fails the gate once the lint stops firing, so a suppression can't outlive its cause. Exception: a lint `expect` can't see fulfilled — emitted from inside a function body, or behind a proc-macro expansion (`#[napi]`) — where the expectation reads as dead however placed. Those keep `#[allow]` **and** a comment saying why `allow`, not `expect`.

## Canonical References

**Implementations** (versions pinned in `crates/tsv_debug/sidecar/package.json`, the whole tree in its `package-lock.json`):

- Prettier (`../prettier/`) — formatting reference; read source for layout logic
- prettier-plugin-svelte (`../prettier-plugin-svelte/`) — formatting reference for Svelte templates
- Svelte compiler (`../svelte/`) — parsing reference
- acorn-typescript (`../acorn-typescript/`) — AST-shape reference for TypeScript
- TypeScript (`../typescript/`) — what is an error (./docs/conformance_tsc.md); not pinned in the sidecar

**IMPORTANT**: Read `../prettier/` source instead of searching the web for formatting behavior. Key files: `src/language-js/print/assignment.js` (assignment layout), `src/language-js/print/call-arguments.js` (call arg expansion), `src/language-js/print/member-chain.js` (chain formatting), `src/language-js/print/binaryish.js` (binary operators).

**Specs** — consult BEFORE implementing CSS/HTML/JS features (don't search the web):

- CSS — `../csswg-drafts/`
- CSS Houdini — `../css-houdini-drafts/` (the Houdini Task Force's own repo, not part of `csswg-drafts`; home of `css-properties-values-api`, the `@property` spec)
- HTML — `../html/`
- DOM — `../dom/`
- ECMAScript — `../ecma262/`
- test262 — `../test262/`
- Web data — `../webref/`

**Workflow**: Read local spec → `canonical_parse` to test behavior → `compare` to check formatting.
