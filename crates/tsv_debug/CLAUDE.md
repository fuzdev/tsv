# tsv_debug

> Developer tooling crate — fixtures, comparisons, corpus runs. Runs a Node sidecar for the canonical JS tools.

Unlike `tsv_cli` (pure Rust, production binary), `tsv_debug` validates and debugs `tsv` against external sources of truth: Prettier (formatting), Svelte's compiler (parsing), acorn-typescript (TS AST shape). It never ships, and no shipped crate links it.

The commands for a formatting or parsing question, with their traps, are in [../../CLAUDE.md §Debug Tooling](../../CLAUDE.md#debug-tooling), and `cargo run -p tsv_debug -- --help` lists the rest (the audits that need instrumentation, such as `gap_audit`, only under `--features _internal_audits`). `src/lib.rs` lists the modules, and each one's own doc says what it holds.

- **Fixtures (creating, updating, validating)**: read [docs/fixture_overview.md](../../docs/fixture_overview.md) for the rules and `src/fixtures/validation/mod.rs` for the file that holds each. The commands share the model in `src/fixtures/`. The compile, strip and import trees each have a module of their own: `compile_fixtures.rs`, `strip_fixtures.rs`, `imports_fixtures.rs`.
- **The oracle (a new JS tool, a pin, the process pool)**: read the header of `sidecar/sidecar.ts`, then `src/sidecar/mod.rs` and `actor.rs`.
- **Whether two templates render alike**: read `src/render_normalize.rs` (what the compiler trims) and `src/render_browser.rs` (what the browser then ignores). The sidecar's `svelte-render-key` is the authority over both.
- **An audit**: read its section in [docs/audits.md](../../docs/audits.md), its command's module doc, and `src/audit/mod.rs`, which says what each shared part is for.
- **Adding a command**: a `FromArgs` struct in its own module under `src/cli/commands/`, declared in that `mod.rs`, with a `Subcommand` variant and a `run` arm in `src/cli/mod.rs`. A new audit also takes an `npm run` script (in `check`, if it gates there), and a row and a section in [docs/audits.md](../../docs/audits.md); [benches/js/CLAUDE.md §Gate map](../../benches/js/CLAUDE.md#gate-map) changes only for a cadence it doesn't name.
- **The Svelte-compiler harnesses**: read [docs/compile_tooling.md](../../docs/compile_tooling.md).
- **The tape**: read [docs/tape_format.md](../../docs/tape_format.md), `src/tape.rs` for the printback and the grading, and `src/transcoder/` for the oracle.
- **The typechecker harness**: read [docs/typechecker.md](../../docs/typechecker.md), then `src/tsc_conformance/mod.rs`.
- **test262**: read [docs/conformance_test262.md](../../docs/conformance_test262.md), then `src/test262/`.
- **Profiling commands**: read [docs/performance.md](../../docs/performance.md).

## The oracle sidecar

- **It runs in place, from the source tree the binary was built from**, with `npm ci --prefix crates/tsv_debug/sidecar` run there. A second checkout (a worktree, a copy) needs an install of its own.
- **Its whole reach is a read grant on its own directory**: no writes, child processes, or workers, and on Node 26 no network (Node 24's permission model doesn't fence the network).
- **The oracle is the install.** The committed manifest pins the canonical packages exactly, and the lock the tree beneath them. The actor refuses a missing install, one whose npm record (`node_modules/.package-lock.json`) differs from the lock, and a package whose `package.json` `version` differs from its entry, so a lock changed since the install can't move the oracle silently. An edit to any other file inside the install passes unseen. A bump re-baselines every fixture: follow [docs/benchmarks.md](../../docs/benchmarks.md) §"Canonical baseline is coupled".
- **Node alone runs it**: the first executable `node` in an absolute entry of `PATH`, with a cleared environment, so a caller's `NODE_OPTIONS` or locale can't reach the oracle. Deno and Bun are refused, and so is a Node below `engines.node` in `sidecar/package.json`. The oracle packages stay dynamic imports after the refusal, so another runtime never loads them.
- **The recursion limit is the runtime's.** How deeply nested an input the oracle accepts is set by the Node running it, not by the oracle's packages: Node refuses nesting somewhat shallower than Deno does running the same script, and the error an over-deep input gets (its text, and the position an acorn error names) depends on the Node version, so CI's Node and a local one can answer such an input differently. No fixture reaches those depths; the corpus gates that go through the sidecar grade such an input by the limit of whichever Node answers.
- **`PRETTIER_DEBUG` stays set.** Without it prettier-plugin-svelte echoes a `<script>` it failed to format, and the failure reads as stable output.
- **A command that makes many sidecar calls fans out through `spawn_work_stream`**, or calls `sidecar::init_bulk_pool` first: the pool's size is fixed at the first call.
- **Never retry a request that was delivered.** A dead process is replaced only for a request it never accepted. A failure after that, or an empty output from prettier for non-empty input, is a hard error, so a flaky oracle stays loud.
- **The pool's tasks run on the sidecar's own runtime, never the caller's.** A `#[tokio::test]` runtime that first touched the pool would take them down with it, and every later test would find a dead process.
- **The sidecar splits its input on LF alone, never with `node:readline`**, which also ends a line at U+2028 and U+2029, characters serde_json writes raw inside a request's strings.
- **A new JS tool** is a case in `sidecar.ts`'s `dispatch` switch plus a typed wrapper in `src/sidecar/mod.rs`.

## Rules

- **Reuse `tsv_cli`'s infrastructure, don't reimplement it.** A new content-processing command takes its input through `tsv_cli::cli::input::InputArgs` (a few deliberately take a narrower surface: the single-language compile commands, `line_width`, `render_compare`, and the profiling and corpus commands, which take path lists). The fixture gate derives its tabbed `expected.json` bytes through the CLI's own `--pretty` route, so every fixture exercises it.
- **"Ours" is `format_source`, everywhere.** It dispatches to the language crates' public `format`, and the CLI's `commands/format.rs` holds the same dispatch in `format_one` and in `WorkerFormatters::format`: change all three. A goal of `None` is the unnamed source type (module retried as a script), not `Goal::Module`.
- **Read a wire into a tree only through `src/json.rs`**, whose readers have serde_json's recursion limit off: the default refuses nesting that tsv and every oracle accept. `audit::properties::streamed_node_census` streams a wire into counts and builds no tree; the sidecar's manifest and lock and `gap_audit`'s `--since` file are not wires.
- **Every thread that parses, prints or reads a wire reserves at least `tsv_lang::STACK_SIZE`**, the tokio runtimes included. That is what makes the unbounded reads sound.
- **The render models collapse `[ \t\r\n]` alone**, never `\s`, a form feed or `String.prototype.trim`, in `sidecar.ts` and its Rust twin `is_collapsible_ws`. A character they collapse is one they call invisible, so a wider class vouches for a formatter that respells it.
- **Keep the browser model out of `render_normalize`.** `ast_diff --render`, `roundtrip_audit` and `fuzz` ask whether the document changed, and it would hide a whitespace node appearing beside a block element.
- **`normalize_oracle_dialect` goes on the oracle side wherever it is compared with tsv's import or export shape.** `benches/js/lib/oracle_dialect.ts` is its twin: change both.
- **The import oracle walks the canonical parser's tree, never tsv's AST**, except in a fixture whose `oracle.txt` says that parser rejects the input, where the same walk reads tsv's parse wire; and the transcoder stays a second implementation of the tape that no binding ships. Each grades tsv only while it is independent.
- **Declare every module in `lib.rs`, never in `main.rs`.** The integration tests (the workspace root's `tests/`) reach them through the lib, and `cargo doc` skips the bin, whose name collides with the lib's, so `docs:audit` would not see it.
- **A corpus walk goes through the shared parts**: its files from `resolve_seed_files` (`cli/commands/profile.rs`), its subject filter from the predicates beside it (`is_input_invalid_fixture`, `is_ts_family`, `is_svelte`), never an extension or name test of its own, its loop, when parallel, on `audit::parallel::run_pool` (through `audit::sweep` when it formats each file as authored) or on `spawn_work_stream` when it calls the sidecar, its floor from `audit::vacuity`, its finding list through `sort_findings_by_path`. A hand-rolled one can grade nothing and pass, or print a report that depends on `--jobs`. A known-bug snapshot is a `Ratchet`.
- **The ledger-driven audits' unit tests need the feature**: `cargo test -p tsv_debug --features _internal_audits --lib`, or `npm run test:audits`, the one gate that runs them. `gap_audit`, `blank_audit` and the `audit::` modules they share are compiled out of a default build, so a plain `cargo test` skips their tests and passes.
- **`compile_fuzz` mutates at the feature level, not in bytes**: a mutant the oracle can't compile grades nothing.
- **A `--stdin` request server is `serve_ndjson`**, whose client is `benches/js/lib/tsv_debug_server.ts`.
- **The tsc-conformance pins are split by meaning.** The counts that drift live in `cli/commands/tsc_conformance_pins.txt`, which only `tsc_conformance run --update` writes. The gates that must read zero and the oracle-side counts are hand-edited Rust: consts in `cli/commands/tsc_conformance/pins.rs` and beside `CRASH_EXCLUSIONS` in `tsc_conformance/runner/grade.rs`, and emptiness checks (panics, the lib error channels) in `cli/commands/tsc_conformance/gates.rs`.
- **`tsv_debug` is `tsv_check`'s only consumer**, which is what keeps the checker free for shipped artifacts: [`tsv_check`](../tsv_check/CLAUDE.md).
