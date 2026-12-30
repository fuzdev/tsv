# tsv_cli

> Production CLI for `tsv` — pure Rust, no Deno

Ships the `tsv` binary: `format`, `parse` and `strip` over the language crates. The library target is the binary's internals, hidden from docs.rs: published with the crate, but no public API.

- **What a user meets (input modes, flags' meaning, exit codes, streams, discovery, parallelism)**: read [`docs/cli.md`](../../docs/cli.md), and change it with the behavior. The strip's verdicts: [docs/strip.md](../../docs/strip.md).
- **Adding a command or a flag**: read [docs/cli.md §Command Pattern](../../docs/cli.md#command-pattern), then the `help/*.txt` rule below. The npm READMEs describe the flags too: `../tsv_wasm/README_all.md` and `../tsv_napi/npm/README.md`.
- **Reading a single input, settling its parser or its goal**: read `src/cli/input.rs`.
- **The walk, a named path's scope, reading ignore files**: read `src/cli/discover.rs`. Whether an entry is pruned or formatted, and the text of every warning but the unreadable-ignore-file one: [`tsv_discover`](../tsv_discover/CLAUDE.md).
- **Formatting many files**: read `src/cli/commands/format.rs` for its two routes, and `src/cli/pool.rs` for the workers and the queue they share with the walk.
- **Spawning a thread, or a `--jobs` ceiling**: read `src/cli/stack.rs`, and [docs/cli.md §Recursion Depth](../../docs/cli.md#recursion-depth) for the contract.
- **Printing anything**: read `src/cli/out.rs`.
- **Testing**: the binary's tests are the workspace root's `tests/cli_tests/`, and `tests/discovery_parity.rs` for the walk.

## Rules

- **Every behavior, message and exit code has a second copy in JS**, `crates/tsv_wasm/npm/cli.js`. Change both, with the tests of each: [docs/cli.md §Binary Structure](../../docs/cli.md#binary-structure) names them.
- **Dependencies are the language crates, `tsv_lang`, `tsv_ignore`, `tsv_discover` and `argh`, nothing else.** No `serde`: the binary never deserializes, and `--pretty` re-indents the writer's bytes. Reading the wire back into a `serde_json::Value` would refuse, at serde_json's default recursion limit, nesting the compact route just emitted.
- **The `json` and `locations` features of the language crates are mandatory**: `parse` always goes through the wire writer; the internal AST is never serialized.
- **The CLI keeps no format entry point of its own.** It calls the language crates' `format` functions and `Formatter`. `commands/format.rs` holds the dispatch twice (`format_one` for `--content`/`--stdin`, `WorkerFormatters::format` for paths) and `tsv_debug`'s `format_source` repeats it, so a change to which function or options a path or a parser reaches belongs in all three.
- **What a path settles is one value**, `SourceReading` (`cli/input.rs`): the parser, and for TypeScript's the goal and the dialect. A `--parser` value is a `NamedParser`, which converts to one: `js` is the TypeScript parser in its JS dialect, so a command holds a `SourceReading`, never a parser alone. `ParserType::from_extension` is private to it, since a caller that took the parser alone would read a `.js` file as TypeScript. `cli.js` restates it as `reading_from_path`.
- **`pub` items under `cli::` and in `json_utils` are a contract with `tsv_debug` and the root tests.** Renaming or moving one ripples through them.
- **`main.rs` spells out `argh::from_env`'s body on purpose**: it pins the command name in argh's errors to `tsv`, where `argv[0]` reads `tsv.exe` on Windows, and exits 2 on a bad command line where argh exits 1.
- **The help text is `help/*.txt`, not argh's.** After an edit run `npm run help:update`, which copies it into `cli.js`. A new command needs its own `help/<name>.txt`, and a const and a `help_text` arm in `src/cli/mod.rs`: without the arm its `--help` would print the top-level text, which `every_command_prints_its_own_help` (`src/cli/mod.rs`) refuses. The commands' argh doc comments are never printed; argh requires them, so they stay one-liners.
- **Never `println!` or `eprintln!`**: each panics when its reader has gone (`| head`), and a closed reader is not a failure: the run finishes and exits with its own verdict. Write through `out_line!` / `err_line!` or `cli::out`; clippy fails a print macro in this crate. A path goes to stdout through `path_bytes` and to stderr through `path_text`, and an argument refusal exits through `exit_with_error`.
- **Never build a bare `thread::Builder`.** `stack::sized_thread` is the constructor for a thread that parses, prints or walks; the one the whole subcommand runs on is the library's, through `run_on_sized_stack`. Both reserve `tsv_lang::STACK_SIZE`, because a stack overflow is not a catchable panic: it aborts a directory run that has already rewritten files. The one deliberate opt-out is `tsv_debug`'s tsc-conformance sweep, which reserves far more.
- **A refused spawn never reaches an `expect`.** The pool narrows, down to the calling thread. On the streamed route a panic there would unwind past the walk the workers wait on.
- **Per-file `catch_unwind` does nothing in the prebuilt binaries**, whose `release` profile aborts on a panic. It works in the dev and corpus profiles and in a `cargo install` build.
- **An argument is refused before any input is read**, and a second input arm before every other argument check, so a refused `--stdin` never waits on its writer (`InputArgs::resolve_with_source_type`).
- **A named file is held to the extension check first**, unless `parse`'s `--parser` says what to read it as. The parser dispatch behind a path has no unknown arm, so an unsupported extension would be parsed as TypeScript (a `.json` file can even format *successfully* into invalid JSON).
- **A streamed walk deduplicates nothing**, so `discover_into`'s caller owes two things: report in sorted-path order whatever order the work finished in, and stream only a single root, since overlapping roots yield a file twice. Every other argument shape collects the whole set first.
- **The default pool is deliberately narrower than the logical CPU count** where Linux reports SMT (`pool::default_jobs`), and equal to it elsewhere: the work is memory-bound.
- **Both routes floor the pool at one worker.** `--jobs 0` means `--jobs 1`; a pool of none would leave the calling thread to format every file, on the streamed route only once the walk is over.
- **`WorkQueue` wakes as many threads as there is new work for, never all of them until the walk ends**, and hands a path out of its slot rather than copying it. Both are deliberate: a `notify_all` per batch is correct but wasteful when the walk is the bottleneck.
