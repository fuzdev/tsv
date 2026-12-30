#!/usr/bin/env node
/**
 * The `tsv` bin - mirrors the native `tsv_cli` contract (subcommands, flags,
 * exit codes, output streams, traversal rules) over whichever engine
 * `./index.js` resolves to: one source shipped verbatim in both
 * `@fuzdev/tsv-wasm` (WASM) and the native `@fuzdev/tsv` (N-API). The Rust
 * `tsv_cli` binary is still the fast path for large trees - the per-file
 * engine tax is the gap, not the driver.
 *
 * Path mode formats in parallel on `node:worker_threads` behind `--jobs`,
 * spawning this same file as its own worker (`isMainThread` splits the two
 * roles). A pool only pays for itself once the job is big enough to amortize
 * its startup, so the *default* waits for `WORKER_FILE_THRESHOLD` files; an
 * explicit `--jobs N` is honored up to the native CLI's ceiling of 4x the
 * logical CPUs (`clamp_worker_count`, restated here so both surfaces refuse
 * the same numbers), announced when it bites. Under it, the count is clamped
 * to the file count, and a worker the host refuses narrows the pool (see
 * `format_files_parallel`) rather than failing the run. `--content`/`--stdin` and
 * `--list` stay on one thread either way. So does a `--jobs 1` run on the WASM
 * engine - except that a file whose format ran out of V8's stack on this thread is
 * retried in a one-worker pool (`retry_overflowed_files`) - while on the N-API
 * engine path mode NEVER formats on the main thread: a one-file run takes a pool of
 * one worker (`resolve_route`), since a native stack overflow is a SIGSEGV no catch
 * survives and only a pool worker carries the reserved stack (see
 * `WORKER_STACK_SIZE_MB`).
 * Which engine a worker binds is decided by whether the main thread's
 * `./index.js` exposes a `wasm_module`: the WASM package hands the compiled
 * module across and the worker initializes from it (compiled code is shared
 * process-wide, so no worker recompiles), while the N-API package has no such
 * export and its workers just load the addon. That same discriminant sizes the
 * pool - both the threshold and the worker count are per engine, because a WASM
 * run shares its cores with V8's wasm tier-up and a native one doesn't.
 * A WASM trap (deeply nested input) is contained to its file on either path:
 * `format_one` reinstantiates the engine and carries on (see
 * `recover_engine_suffix`).
 *
 * Exit codes: `format` - 0 clean, 1 would-change (`--check`), 2 errors;
 * `parse` - 0 parsed, 1 the input does not parse, 2 a usage or read error;
 * `strip` - 0 stripped, 1 refused, 2 a parse or usage error.
 * A malformed command line (argh's own refusals, `--version` beside a subcommand) exits 2
 * for every command, as every command's post-parse usage/validation errors (an invalid
 * `--source-type` or `--dialect`, conflicting inputs) and read errors do.
 */

import { Buffer } from 'node:buffer';
import {
	existsSync,
	lstatSync,
	readdirSync,
	readFileSync,
	readSync,
	realpathSync,
	statSync,
	writeFileSync,
	writeSync
} from 'node:fs';
import { availableParallelism } from 'node:os';
import {
	basename,
	dirname,
	isAbsolute,
	join,
	relative as path_relative,
	resolve as path_resolve,
	sep
} from 'node:path';
import { isMainThread, parentPort, Worker, workerData } from 'node:worker_threads';

/** The compiled module a worker inherited from the main thread, or `undefined`
 * on the main thread and in an N-API worker (whose package exports none). */
const inherited_wasm_module = isMainThread ? undefined : workerData?.wasm_module;

/**
 * The engine, resolved before anything else runs.
 *
 * A worker handed a compiled `wasm_module` binds through `./worker.js`, the
 * package's no-auto-init entry, so it initializes from the module the main
 * thread already compiled instead of reading and compiling the `.wasm` again.
 * Every other role - the main thread, and an N-API worker, whose package
 * exports no `wasm_module` - loads `./index.js`, which auto-initializes. The
 * dynamic import is what makes that choice possible at all: a static one is
 * hoisted above the branch, so the worker would have paid for `./index.js`
 * before it could ask.
 *
 * A main thread whose engine fails to load (`@fuzdev/tsv`'s missing platform package,
 * a WASM instantiation failure) reports it as an error and exits 2, where an uncaught
 * throw would exit 1 - `--check`'s would-change. A synchronous, best-effort write: the
 * output helpers below are not initialized yet. A worker rethrows, to its pool.
 */
const engine = await (async () => {
	if (inherited_wasm_module === undefined) return import('./index.js');
	const lazy = await import('./worker.js');
	lazy.init_sync({ module: inherited_wasm_module });
	return lazy;
})().catch((error) => {
	if (!isMainThread) throw error;
	try {
		writeSync(2, `Error: ${error_message(error)}\n`);
	} catch {
		// nowhere left to say it
	}
	process.exit(2);
});

/**
 * Which engine this copy is bound to. The same `wasm_module` export that
 * decides how a worker binds also decides how the pool is *sized*, because the
 * two engines have different amounts of machine left to give a worker: see
 * `WORKER_FILE_THRESHOLD` and `default_jobs`.
 *
 * Answered per role rather than from `engine` alone - a WASM worker binds
 * `./worker.js`, which exports no `wasm_module` of its own, so asking the
 * engine there would say "native".
 */
const IS_WASM_ENGINE = isMainThread
	? engine.wasm_module !== undefined
	: inherited_wasm_module !== undefined;

const { IgnoreStack } = engine;

/** tsv's native ignore file, discovered hierarchically (one per directory).
 * Mirrors `FORMATIGNORE_FILE`. */
const FORMATIGNORE_FILE = '.formatignore';

/** Prettier's ignore file - read hierarchically inside a git repo (one per
 * directory, like `.formatignore`) for drop-in compat, and shadowed by *presence*
 * of a *sibling* `.formatignore` (used alone for that directory when present, even
 * if present-but-unreadable); the shadow is flagged by a heads-up. Never read
 * outside a repo - there a target-root `.prettierignore` triggers a heads-up
 * warning instead. Mirrors `PRETTIERIGNORE_FILE`. */
const PRETTIERIGNORE_FILE = '.prettierignore';

/** The git ignore file, discovered hierarchically (one per directory) and only
 * inside a git repo, matching git. */
const GITIGNORE_FILE = '.gitignore';

const FORMATTERS = {
	svelte: engine.format_svelte,
	typescript: engine.format_typescript,
	css: engine.format_css
};

/**
 * The parse family, loaded by the `parse` command alone: it lives on the package's
 * `./parse` entry (`parse.js`, a file both packages ship), whose static graph holds the
 * tape decoder, so a `format` or `strip` run never loads parse code. Each parser returns
 * the span-only tree decoded from the engine's tape, which `parse` stringifies;
 * `{locations: true}` (`parse --locations`) decodes the same tape with its `loc` in place.
 */
async function load_parsers() {
	const parse = await import('./parse.js');
	return {
		svelte: parse.parse_svelte,
		typescript: parse.parse_typescript,
		css: parse.parse_css
	};
}

/**
 * How many in-scope files it takes before worker threads are worth their
 * startup. Below this the run stays on the main thread: bringing a pool up
 * costs tens of milliseconds (module resolution and per-isolate setup, paid
 * once per worker), which a small job never earns back - and unlike the native
 * CLI's ~50us thread spawn, that cost is large enough to have to gate on.
 * Clamping the worker count to the file count (as the native CLI does) is not
 * enough on its own: two workers over four files is still a losing trade.
 *
 * One value per engine, because the crossover is not a property of the driver.
 * Measured by sweeping file count against `--jobs 1` on a real tree (outline's
 * 1648-file TypeScript subset, size-stratified subsets, quiet machine, 6
 * physical cores): the pool breaks even at ~565 files on WASM and ~394 on
 * N-API. Both constants sit above their crossover on purpose - below it a pool
 * costs wall time *and* ~1.5x the CPU and RSS, while above it staying serial
 * costs only wall time, so being late is the cheaper error.
 *
 * File count is only a proxy for work: one 500 KB file outweighs a hundred
 * small ones and still stays on this thread, which is correct anyway (a single
 * file can't be split), but it means these can only ever be approximately
 * right. A byte-count gate would track the real quantity, and was declined: it
 * needs a `stat` per discovered file, which `readdirSync(withFileTypes)` does
 * not give for free.
 */
const WASM_WORKER_FILE_THRESHOLD = 768;
const NATIVE_WORKER_FILE_THRESHOLD = 512;
const WORKER_FILE_THRESHOLD = IS_WASM_ENGINE
	? WASM_WORKER_FILE_THRESHOLD
	: NATIVE_WORKER_FILE_THRESHOLD;

/** Workers per logical CPU an explicit `--jobs` is held to - the native CLI's
 * ceiling (`MAX_WORKERS_PER_LOGICAL_CPU` in `tsv_cli`'s `cli/stack.rs`),
 * restated here by hand like the pool's warning strings; the package test
 * reads both spellings and fails on drift, so the two surfaces refuse the
 * same numbers. Declared with the other pool constants, above the `main()`
 * call - a `const` below it is dead-zoned for the whole run. */
const MAX_WORKERS_PER_LOGICAL_CPU = 4;

/** The stack, in MiB, every pool worker reserves - the native CLI's `STACK_SIZE`
 * (`tsv_lang`'s `stack.rs`), restated by hand like the ceiling above and gated against
 * it by the package test. A V8 worker takes Node's `resourceLimits.stackSizeMb` (4 MiB
 * unless set) where the main thread has ~1 MiB, so a deep file formatted on one route
 * and overflowed on the other, and which route ran depended on how many OTHER files the
 * tree held. Reserving the native size in every worker, and retrying a main-thread
 * overflow in one (`retry_overflowed_files`), gives every route the worker's ceiling
 * (on the WASM engine, the module's own stack). The reservation is committed lazily, so it
 * costs address space and ~no memory. Bun and Deno ignore the option. */
const WORKER_STACK_SIZE_MB = 32;

/** Valid `--parser` values (shared by `format` and `parse` - `FORMATTERS` and
 * `load_parsers`' tables are keyed by the same names). */
const PARSER_NAMES = new Set(['svelte', 'typescript', 'css']);

/** The extensions `tsv strip` takes - the native `tsv_discover::STRIPPABLE_EXTENSIONS`,
 * restated (pinned by the strip CLI rows both bins run). */
const STRIPPABLE_EXTENSIONS = ['ts', 'mts', 'cts'];

/** The JS extensions, whose files are read as JS (`dialect_from_extension`) and which `tsv strip`
 * refuses with a message of their own - restated from `tsv_discover`, as above. */
const JS_EXTENSIONS = ['js', 'mjs', 'cjs'];

/** Whether a WASM engine reinstantiation already failed on this thread - one
 * warning per thread, not one per remaining file (each worker is its own module
 * instance with its own copy, so a pool of N can warn N times; the recovery
 * itself is per-instance too, so the scope is the right one). Declared with the
 * other module state above the `main()` call: a `let` below it is dead-zoned for
 * the whole run. */
let engine_recovery_failed = false;

/**
 * Recover the WASM engine after a trap, returning the suffix `format_one`
 * appends to that file's error message.
 *
 * A trap poisons the whole instance (the shadow-stack pointer is a mutable
 * global the trap never restores), so without recovery every later file on this
 * thread reports a bogus `memory access out of bounds`. `reinstantiate` - the
 * WASM packages' trap-recovery hook, present on both the auto-init entry and
 * the worker entry - swaps in a fresh instance from the already-compiled
 * module (no recompile), and every already-bound export follows it. The native
 * package exports no such hook and needs none: it runs no instance to poison
 * (its overflow is a process-fatal SIGSEGV), so there the suffix is empty and
 * a `WebAssembly.RuntimeError` cannot arise. `cause` is the error that stranded
 * the instance - a trap, or the `RangeError` V8 raises when a deep call exhausts
 * the engine's native stack first - and only words the suffix. The discovery
 * `IgnoreStack`s are freed deterministically (see `discover_files`/`collect_root`),
 * so no stale wasm-backed handle survives into the fresh instance.
 */
function recover_engine_suffix(cause) {
	if (engine.reinstantiate === undefined) return '';
	const trapped = cause instanceof WebAssembly.RuntimeError;
	if (!engine_recovery_failed) {
		try {
			engine.reinstantiate();
			return trapped
				? ' (WASM engine trapped and was reinstantiated)'
				: ' (WASM engine reinstantiated)';
		} catch (error) {
			engine_recovery_failed = true;
			eprint(
				`warning: could not reinstantiate the WASM engine after ${trapped ? 'a trap' : 'a RangeError'} (${error.message}); remaining files on this thread may fail\n`
			);
		}
	}
	return trapped
		? ' (WASM engine trapped; reinstantiation failed)'
		: ' (WASM engine reinstantiation failed)';
}

/**
 * Free a wasm-backed `IgnoreStack` deterministically, so its bytes return to the
 * engine now rather than at GC (and a handle outliving a post-trap
 * `reinstantiate` is leaked by the registry's guard rather than freed). Engine-split: the native addon's
 * `IgnoreStack` is a napi-rs class with no `free()` - napi-rs owns its
 * lifetime, and there is no instance to poison there - so absence is a no-op,
 * not an error.
 */
function free_ignore_stack(stack) {
	if (typeof stack.free === 'function') stack.free();
}

// BEGIN GENERATED HELP - `npm run help:update` writes this region from
// crates/tsv_cli/help/*.txt, the one source of both tsv bins' help: edit those.
const HELP = `Usage: tsv <command> [<args>]
       tsv --version

tsv: formatter and parser for Svelte, TypeScript, and CSS, and a TypeScript
type stripper.

Commands:
  format            Format source code in place (near-Prettier output)
  parse             Parse source code into AST JSON
  strip             Strip the types from TypeScript, keeping every character's
                    line and column
  help              Print help for a command: tsv help <command>, or
                    tsv <command> --help

Options:
  --version         print the tsv version
  --help, help      display usage information

Exit codes:
  format            0 clean, 1 would change (--check), 2 errors
  parse             0 parsed, 1 the input does not parse, 2 a usage or read
                    error
  strip             0 stripped, 1 refused, 2 a parse, read or usage error
  A malformed command line exits 2 for every command.
`;

const FORMAT_HELP = `Usage: tsv format <paths...> [--check | --list] [--jobs <n>]
       tsv format (--content <s> | --stdin) --parser <p> [--source-type <t>]
                  [--dialect <d>] [--check]

Format source code in place (near-Prettier output).

Paths are formatted in place (written only when the output differs) and the
changed paths print to stdout; --content/--stdin print the formatted source to
stdout. One input per run: paths, --content, or --stdin.

Directories recurse over .ts/.mts/.cts/.js/.mjs/.cjs/.svelte/.css. Discovery
is gitignore-aware: inside a git repo it honors .gitignore (hierarchically,
like git) plus hierarchical .formatignore / .prettierignore; outside one, only
.formatignore. A named file or directory is bounded by the ignore files alone:
one they exclude is skipped (quietly for a file a .formatignore or
.prettierignore excludes, with a warning otherwise), and a named file's
extension must still be one tsv formats.

Arguments:
  <paths...>        files and/or directories

Options:
  --content <s>     content to format, printed to stdout (requires --parser)
  --stdin           read from stdin, print to stdout (requires --parser)
  --parser <p>      parser type: svelte | typescript (alias: ts) | css;
                    --content/--stdin only, paths use the extension
  --source-type <t> TypeScript parse goal: script | module. Unset: parsed as a
                    module, retried as a script if that fails (a .mjs/.mts
                    path is a module by name). --content/--stdin only; an
                    error with svelte/css
  --dialect <d>     language to read the text in: js | ts (default: ts). js is
                    no check: type annotations are still accepted.
                    --content/--stdin only, paths use the extension; an error
                    with svelte/css
  --check           check instead of writing/printing: exit 1 if any input
                    would change
  --list            list the discovered in-scope files (one per line) without
                    formatting; path mode only, not with --check
  --jobs <n>        worker thread count; path mode only (default: sized to
                    this machine; explicit values capped at 4x logical CPUs)
  --help, help      display usage information

Exit codes: 0 clean, 1 would change (--check), 2 errors.
`;

const PARSE_HELP = `Usage: tsv parse <file> [--parser <p>] [--source-type <t>] [--dialect <d>]
                 [--pretty] [--locations]
       tsv parse (--content <s> | --stdin) --parser <p> [--source-type <t>]
                 [--dialect <d>] [--pretty] [--locations]

Parse source code into AST JSON, printed to stdout. One input: a file,
--content, or --stdin. A file's parser is picked from its extension unless
--parser names one.

Arguments:
  <file>            file path (parser auto-detected from the extension)

Options:
  --content <s>     content to parse (requires --parser)
  --stdin           read from stdin (requires --parser)
  --parser <p>      parser type: svelte | typescript (alias: ts) | css
  --source-type <t> TypeScript parse goal: script | module (default: module).
                    script parses a standalone script: await is an ordinary
                    identifier, and import/export declarations, import.meta
                    and a top-level for await are errors; the script is sloppy
                    unless a "use strict" directive prologue says otherwise. An
                    error with svelte/css
  --dialect <d>     language to read the source in: js | ts. Unset: a file's
                    is its extension's (.js/.mjs/.cjs js, else ts), and
                    --content/--stdin are ts. js is no check: type annotations
                    are still accepted. An error with svelte/css
  --pretty          pretty-print JSON output
  --locations       emit per-node loc (line/column) beside the start/end
                    offsets (svelte also name_loc). The default wire is
                    span-only, as on every binding; loc is derivable from the
                    offsets plus source
  --help, help      display usage information

Exit codes: 0 parsed, 1 the input does not parse, 2 a usage or read error.
`;

const STRIP_HELP = `Usage: tsv strip (<file> | --content <s> | --stdin) [--source-type <t>]
                 [--check]

Strip the types from TypeScript, keeping every character's line and column.

Prints the JS to stdout byte for byte: every type-only range blanked to
whitespace, no trailing newline added, line endings kept. One input: a
.ts/.mts/.cts file, --content, or --stdin. Read as a module, retried as a
script if that fails, as format reads it; a .mts file is a module by name.

Arguments:
  <file>            file path (.ts/.mts/.cts)

Options:
  --content <s>     content to strip, printed to stdout
  --stdin           read from stdin, print to stdout
  --source-type <t> TypeScript parse goal: script | module. Unset: parsed as a
                    module, retried as a script if that fails.
                    --content/--stdin only
  --check           write nothing to stdout: exit 1 on a refusal, 2 on a parse
                    error
  --help, help      display usage information

Exit codes: 0 stripped, 1 refused (TypeScript that type blanking cannot erase,
such as an enum), 2 a parse error, a read error or a usage error.
`;
// END GENERATED HELP

/**
 * Each command's argh grammar, as `parse_argv` reads it: every flag - a switch, or a
 * value-taking option whose `parse(value)` returns `{value}` or `{error}` - how many
 * positionals the command takes, its subcommands, and the help it prints. A flag's
 * key in the parsed `values` is its name in snake_case, the field argh derives the
 * flag from. Declared above the top-level `await`, for the reason `WRITE_BACKOFF` is.
 */
const FORMAT_ARGS = {
	options: {
		'--content': {},
		'--stdin': { switch: true },
		'--parser': { parse: parser_type_from_str },
		'--source-type': {},
		'--dialect': {},
		'--check': { switch: true },
		'--list': { switch: true },
		'--jobs': { parse: usize_from_str }
	},
	positionals: Infinity,
	help: FORMAT_HELP
};

const PARSE_ARGS = {
	options: {
		'--pretty': { switch: true },
		'--content': {},
		'--stdin': { switch: true },
		'--parser': { parse: parser_type_from_str },
		'--source-type': {},
		'--dialect': {},
		'--locations': { switch: true }
	},
	positionals: 1,
	help: PARSE_HELP
};

const STRIP_ARGS = {
	options: {
		'--content': {},
		'--stdin': { switch: true },
		'--source-type': {},
		'--check': { switch: true }
	},
	positionals: 1,
	help: STRIP_HELP
};

const TOP_LEVEL_ARGS = {
	options: { '--version': { switch: true } },
	positionals: 0,
	subcommands: { format: FORMAT_ARGS, parse: PARSE_ARGS, strip: STRIP_ARGS },
	help: HELP
};

/**
 * `Atomics.wait`'s timer cell - the one way to sleep synchronously, which is
 * what `write_fd`'s EAGAIN retry needs. Never notified, so every wait runs its
 * full timeout.
 *
 * WARNING: Declared HERE, above the top-level `await` below, and not beside
 * `write_fd` where it belongs: module evaluation stops at that await, so every
 * `const`/`let` further down is still in its temporal dead zone for the whole
 * of `main()`. Function declarations hoist and are fine anywhere; module STATE
 * is not, and the failure is a `ReferenceError` from whichever call happens to
 * need it first.
 */
const WRITE_BACKOFF = new Int32Array(new SharedArrayBuffer(4));
/** `cpu_topology()`'s one answer per process - declared with the module state, ahead of
 * the `main()` call, since a `let` below it would sit in its temporal dead zone. */
let cpu_topology_cache;

/**
 * The strict UTF-8 decoder every byte read takes - one spelling of the parity
 * contract with Rust's `read_to_string` (`decode_source` says why), shared by the
 * source reads and the ignore-file reads. `fatal` refuses invalid bytes instead of
 * substituting U+FFFD; `ignoreBOM: true` *keeps* a leading BOM (the option name is
 * inverted), as `read_to_string` does. A decoder built without `{stream: true}` is
 * stateless across `decode` calls, so one instance serves the whole run - and it is
 * declared here, above the top-level `await`, for the reason `WRITE_BACKOFF` is.
 */
const UTF8_STRICT = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });

// the two roles this file plays: the CLI itself, and the worker it spawns for
// path-mode formatting (see `format_files_parallel`)
if (isMainThread) {
	await main();
} else {
	run_format_worker();
}

async function main() {
	const { values, subcommand } = parse_argv(process.argv.slice(2), TOP_LEVEL_ARGS);
	// the native `TopLevel::run` order: the version switch first, then the subcommand;
	// and a subcommand beside the switch is refused rather than silently dropped
	if (values.version) {
		if (subcommand !== undefined) {
			exit_with_error(
				2,
				'Error: --version cannot be combined with a subcommand\n\nRun tsv --help for more information.'
			);
		}
		print_version();
		return;
	}
	switch (subcommand?.name) {
		case 'format':
			await run_format(subcommand);
			break;
		case 'parse':
			run_parse(subcommand, await load_parsers());
			break;
		case 'strip':
			run_strip(subcommand);
			break;
		default:
			// no subcommand: argh's required-subcommand refusal, the bytes argh prints for the
			// native CLI (`main` answers a bare `--version` ahead of it, so the subcommand stays required)
			exit_with_error(
				2,
				'One of the following subcommands must be present:\n    help\n    parse\n    format\n    strip\n\nRun tsv --help for more information.'
			);
	}
}

/** `tsv --version` - mirrors the native CLI's top-level version switch, exact
 * output shape (`tsv <version>`). The version is this package's own - read
 * lazily from the sibling package.json (cli.js ships at the package root of
 * both `@fuzdev/tsv-wasm` and `@fuzdev/tsv`, and the published sets move in
 * version lockstep with the native binary). */
function print_version() {
	const pkg = JSON.parse(readFileSync(new URL('./package.json', import.meta.url), 'utf-8'));
	print(`tsv ${pkg.version}\n`);
}

/**
 * Parse argv by argh's grammar - a transcription of argh 0.1's `parse_struct_args`,
 * the loop the native CLI runs, because every word the two parsers read differently
 * is an exit-code or message split between the bins:
 *
 * - `help` / `--help` ahead of `--` sets a flag and parsing CONTINUES: a later
 *   `-`-prefixed word refuses (`Trailing arguments are not allowed after `help``),
 *   an earlier bad value or a later extra positional still errors, and the help
 *   prints only once the whole argv has parsed (`tsv format help` never formats a
 *   directory named `help`);
 * - a word naming a subcommand hands it the rest of argv and ends this level - with
 *   `help` prepended when a help word came first, as argh's `prepend_help` does, so
 *   `tsv help format` is `tsv format help` - whether or not a `--` came before it;
 * - a value-taking flag takes the next word verbatim (`--content --check` formats the
 *   text `--check`), refuses a second occurrence (`duplicate values provided`), and
 *   has its value parsed on the spot, so a bad value errors in argh's words and in
 *   argv order;
 * - there are no inline values (`--flag=value`) and no short flags: any other
 *   `-`-prefixed word is unrecognized - looked up as an own key, so an
 *   `Object.prototype` name (`--constructor`) is unrecognized too;
 * - a positional past the command's last is unrecognized where it appears.
 *
 * Returns `{values, positionals}`, or `{values, subcommand: {name, values,
 * positionals}}` once a subcommand took the rest. Every refusal exits 2 (a usage
 * error) in the exact text the native `main` prints (`exit_argh`).
 */
function parse_argv(args, spec) {
	const values = {};
	const positionals = [];
	let help = false;
	let options_ended = false;
	for (let i = 0; i < args.length; i++) {
		const arg = args[i];
		if (!options_ended && (arg === 'help' || arg === '--help')) {
			help = true;
			continue;
		}
		if (!options_ended && arg.startsWith('-')) {
			if (arg === '--') {
				options_ended = true;
				continue;
			}
			if (help) exit_argh('Trailing arguments are not allowed after `help`.');
			const option = Object.hasOwn(spec.options, arg) ? spec.options[arg] : undefined;
			if (option === undefined) exit_argh(`Unrecognized argument: ${arg}\n`);
			const key = arg.slice(2).replaceAll('-', '_');
			if (option.switch) {
				values[key] = true;
				continue;
			}
			if (i + 1 >= args.length) exit_argh(`No value provided for option '${arg}'.\n`);
			const value = args[++i];
			const parsed = Object.hasOwn(values, key)
				? { error: 'duplicate values provided' }
				: (option.parse?.(value) ?? { value });
			if (parsed.error !== undefined) {
				exit_argh(`Error parsing option '${arg}' with value '${value}': ${parsed.error}\n`);
			}
			values[key] = parsed.value;
			continue;
		}
		const subcommand = spec.subcommands?.[arg];
		if (subcommand !== undefined && Object.hasOwn(spec.subcommands, arg)) {
			const rest = args.slice(i + 1);
			const parsed = parse_argv(help ? ['help', ...rest] : rest, subcommand);
			return { values, subcommand: { name: arg, ...parsed } };
		}
		if (positionals.length >= spec.positionals) exit_argh(`Unrecognized argument: ${arg}\n`);
		positionals.push(arg);
	}
	if (help) {
		print(spec.help);
		process.exit(0);
	}
	return { values, positionals };
}

/** `ParserType`'s `FromStr`, as argh applies it to a `--parser` value: the parser
 * (`ts` is an accepted alias), or the native error text. */
function parser_type_from_str(name) {
	const resolved = name === 'ts' ? 'typescript' : name;
	return PARSER_NAMES.has(resolved)
		? { value: resolved }
		: { error: `Unknown parser type: '${name}'. Valid types: svelte, typescript, css` };
}

/**
 * Rust's `usize::from_str`, as argh applies it to a `--jobs` value: the value as a
 * BigInt, since the bound sits past Number's safe range, or `ParseIntError`'s own text. The accepted set is ASCII digits
 * with an OPTIONAL LEADING `+`, refused above `usize::MAX` - both edges restated,
 * since a value one bin calls an error and the other silently clamps is exactly the
 * drift this hand-mirroring exists to prevent. The bound is the 64-bit `usize` every
 * published platform triple has; a 32-bit native target would refuse lower, and this
 * would have to ask.
 */
function usize_from_str(text) {
	if (text === '') return { error: 'cannot parse integer from empty string' };
	const digits = text.startsWith('+') ? text.slice(1) : text;
	if (!/^\d+$/.test(digits)) return { error: 'invalid digit found in string' };
	const value = BigInt(digits);
	if (value > 18446744073709551615n) return { error: 'number too large to fit in target type' };
	return { value };
}

/** Validate a `--source-type` value (the TypeScript goal axis), or exit 2 - the native
 * CLI validates it after argh, in the command (`parse_source_type_arg`), and a bad value
 * is a usage error in every command. Absent ->
 * `undefined` (the `module` default); the source type only affects the TypeScript
 * parser. */
function resolve_source_type(source_type) {
	if (source_type === undefined || source_type === 'module' || source_type === 'script') {
		return source_type;
	}
	eprint(`Error: invalid --source-type '${source_type}' (expected 'script' or 'module')\n`);
	process.exit(2);
}

/** Validate a `--dialect` value, or exit 2, as `resolve_source_type` does its own: the
 * native `parse_dialect_arg`. Absent -> `undefined`, which leaves the choice to a file's
 * extension, and to TypeScript where no file is named. */
function resolve_dialect(dialect) {
	if (dialect === undefined || dialect === 'js' || dialect === 'ts') return dialect;
	eprint(`Error: invalid --dialect '${dialect}' (expected 'js' or 'ts')\n`);
	process.exit(2);
}

/** Refuse a `--source-type` or a `--dialect` on a language that has neither axis, exit 2:
 * the native CLI's `check_flags_language`, word for word. Svelte hard-wires `Module` and
 * takes its scripts' language from their `lang`, and css has no goal and no dialect, so a
 * caller naming one there asked for something
 * that cannot be honored and must be told; every binding takes that stance
 * (the npm facade's options reader throws on a set key), so this bin is not the one
 * surface that drops the flag silently. Called once the parser is resolved and
 * before the parse/format call, so both are thereafter `undefined` on
 * every other language and one options bag still serves whichever engine. */
function refuse_flags_language(parser, source_type, dialect) {
	if (parser === 'typescript') return;
	if (source_type !== undefined) {
		eprint(
			`Error: --source-type is only supported for typescript (the ${parser} parser has no source type)\n`
		);
		process.exit(2);
	}
	if (dialect !== undefined) {
		eprint(
			`Error: --dialect is only supported for typescript (the ${parser} parser takes no dialect)\n`
		);
		process.exit(2);
	}
}

/**
 * Call `ask` with a throwaway `IgnoreStack`, freeing it on the spot.
 *
 * The argument refusals below are `tsv_discover`'s, taken through the binding so this
 * file never hand-mirrors their text - and they ride the `IgnoreStack` class (the
 * receiver is unused) because a class is what the package facade re-exports. Both come
 * BEFORE any walk has a stack to ask, so each needs one of its own; the `finally` is not
 * optional, since no wasm-backed handle may outlive discovery into a run that can
 * `reinstantiate`.
 */
function with_arg_policy(ask) {
	const arg_policy = new IgnoreStack();
	try {
		return ask(arg_policy);
	} finally {
		free_ignore_stack(arg_policy);
	}
}

/** The refusal for a file whose extension tsv does not handle, or `undefined` for one it
 * does - the binding's `tsv_discover::unsupported_extension_error`, message and all, so
 * this never hand-mirrors the native extension list. */
function unsupported_extension_error(path, policy) {
	return policy === undefined
		? with_arg_policy((p) => p.unsupported_extension_error(path))
		: policy.unsupported_extension_error(path);
}

/** The traversal error for a relative path argument, a root or a file, the working directory
 * cannot resolve - the binding's `tsv_discover::unresolvable_root_error`. */
function unresolvable_root_error(root) {
	return with_arg_policy((policy) => policy.unresolvable_root_error(root));
}

/** Whether `path`'s extension is `ext`, ignoring ASCII case - read as Rust's
 * `Path::extension` reads it, the one reading every dispatch here and in the native CLI
 * takes (`tsv_discover::is_formattable`, `ParserType::from_extension`,
 * `tsv_ts::Goal::from_extension`): off the final component, so a bare dotfile
 * (`dir/.css`) is a stem with no extension; and lowercased, as prettier infers a parser
 * from the lowercased name - `A.TS` is the same kind of file as `a.ts`. */
function has_extension_ignoring_case(path, ext) {
	const name = basename(path);
	return (
		name.length > ext.length + 1 &&
		name[name.length - ext.length - 1] === '.' &&
		ascii_lowercase(name.slice(-ext.length)) === ext
	);
}

/** `text` with its ASCII uppercase letters lowered and every other character kept - the fold
 * behind Rust's `eq_ignore_ascii_case`, which the native extension reads use. `toLowerCase` is
 * the Unicode mapping, which also folds non-ASCII letters (the Kelvin sign U+212A to `k`). */
function ascii_lowercase(text) {
	return text.replace(/[A-Z]/g, (c) => String.fromCharCode(c.charCodeAt(0) + 0x20));
}

/**
 * How a path is read: its parser, and for TypeScript's the source type and the dialect its
 * extension settles, each `undefined` on the other languages. One value, because the extension
 * settles all three - the native `SourceReading::from_path`, or `from_path_with_parser` where
 * the caller names the parser: `typescript` names the JS/TS family, so the extension still
 * picks the dialect within it.
 */
function reading_from_path(path, parser = parser_from_extension(path)) {
	return parser === 'typescript'
		? {
				parser,
				source_type: source_type_from_extension(path),
				dialect: dialect_from_extension(path)
			}
		: { parser, source_type: undefined, dialect: undefined };
}

/** Extension-based parser detection, mirroring the native `ParserType::from_extension`. */
function parser_from_extension(path) {
	if (has_extension_ignoring_case(path, 'svelte')) return 'svelte';
	if (has_extension_ignoring_case(path, 'css')) return 'css';
	return 'typescript';
}

/**
 * The source type a path's own EXTENSION settles, or `undefined` when it settles
 * none - restated by hand from the native `tsv_ts::Goal::from_extension` (as
 * `clamp_worker_count` is), so both `tsv` bins format a path under the same grammar.
 *
 * `.mjs` and `.mts` are ES modules whatever any config says, so the module-then-script
 * fallback has nothing to fall back to there: it exists to reach a legacy sloppy
 * script, which a file that is a module by name cannot be. Every other extension stays
 * `undefined` and takes the fallback. No source the module grammar accepts is affected:
 * the retry fires only on a module parse failure.
 */
function source_type_from_extension(path) {
	return has_extension_ignoring_case(path, 'mjs') || has_extension_ignoring_case(path, 'mts')
		? 'module'
		: undefined;
}

/** The dialect a path's own EXTENSION settles, restated by hand from the native
 * `tsv_ts::Dialect::from_extension`: JS for `.js`, `.mjs` and `.cjs`, so for
 * `.svelte.js` too, and TypeScript for any other. */
function dialect_from_extension(path) {
	return JS_EXTENSIONS.some((ext) => has_extension_ignoring_case(path, ext)) ? 'js' : 'ts';
}

/** Refuse more than one input - any two of a file path, `--content` and `--stdin` - exit 2:
 * the native `refuse_conflicting_inputs`, word for word, asked first in every command,
 * ahead of every other argument check. */
function refuse_conflicting_inputs(values, positionals) {
	const named = [values.content !== undefined, values.stdin === true, positionals.length > 0];
	if (named.filter(Boolean).length > 1) {
		exit_with_error(2, 'Error: --content, --stdin and a file path are exclusive; give one');
	}
}

async function run_format({ values, positionals }) {
	// the input arms are settled first, so each route below reads only its own
	refuse_conflicting_inputs(values, positionals);
	if (values.content !== undefined || values.stdin) {
		format_single(values);
	} else {
		await format_paths(values, positionals);
	}
}

/** `--content`/`--stdin` mode - format one input to stdout (or `--check` it). */
function format_single(values) {
	if (values.jobs !== undefined) {
		exit_with_error(
			2,
			'Error: --jobs applies to file paths; --content/--stdin format a single input'
		);
	}
	if (values.list) {
		exit_with_error(
			2,
			'Error: --list applies to file paths; --content/--stdin format a single input'
		);
	}
	// --source-type and --dialect are content/stdin-only and TypeScript-only; a bad value
	// is a usage error (exit 2). Checked AFTER the --jobs/--list refusals, in the
	// native CLI's order, so a doubly-bad invocation names the same error on both
	// bins. Path mode rejects both in format_paths.
	const source_type = resolve_source_type(values.source_type);
	const dialect = resolve_dialect(values.dialect);
	const flag = values.content !== undefined ? '--content' : '--stdin';
	if (values.parser === undefined) {
		exit_with_error(2, `Error: ${flag} requires --parser <svelte|typescript|css>`);
	}
	refuse_flags_language(values.parser, source_type, dialect);
	const input = values.content !== undefined ? values.content : read_stdin();
	let result;
	try {
		// one bag, handed to whichever formatter - the refusal above leaves both
		// undefined on Svelte and css, which reads as the default
		result = FORMATTERS[values.parser](input, { sourceType: source_type, dialect });
	} catch (error) {
		exit_with_error(2, single_input_failure(error));
	}
	if (!result.ok) exit_with_error(2, result_failure(result.error));
	const formatted = result.code;
	if (values.check) {
		if (formatted !== input) {
			exit_with_error(1, 'would change');
		}
	} else {
		print(formatted);
	}
}

/** Path mode - discover files, format (in parallel above
 * `WORKER_FILE_THRESHOLD`), report in sorted order. */
async function format_paths(values, positionals) {
	if (positionals.length === 0) {
		exit_with_error(2, 'Error: No input provided. Use a file path, --content, or --stdin');
	}
	if (values.parser !== undefined) {
		exit_with_error(
			2,
			'Error: --parser applies to --content/--stdin; file paths use extension detection'
		);
	}
	// Path mode resolves the source type per file instead of taking one for the
	// whole run: a Svelte or CSS file on the same command line has no source type to
	// honor, and every JS/TS file formats under whichever grammar accepts it unless
	// its own extension settles one (`source_type_from_extension`). Mirrors the
	// native CLI's refusal, word for word.
	if (values.source_type !== undefined) {
		exit_with_error(
			2,
			"Error: --source-type applies to --content/--stdin; a file path's goal is its extension's (.mjs/.mts a module, any other JS/TS extension the module grammar retried as a script)"
		);
	}
	// The dialect likewise: a path's extension names it, file by file.
	if (values.dialect !== undefined) {
		exit_with_error(
			2,
			"Error: --dialect applies to --content/--stdin; a file path's language is its extension's (.js/.mjs/.cjs JS, any other JS/TS extension TypeScript)"
		);
	}
	if (values.list && values.check) {
		exit_with_error(2, 'Error: --list and --check cannot be combined');
	}
	// `--jobs` sizes the pool that formats; `--list` spawns none, so a width there is the
	// same category error as with `--content`. Mirrors the native refusal, word for word.
	if (values.list && values.jobs !== undefined) {
		exit_with_error(
			2,
			'Error: --jobs applies to formatting; --list reports the in-scope set without formatting'
		);
	}
	// An explicit `--jobs` is held to the machine's ceiling AHEAD of discovery, as the
	// native CLI sizes its pool before it walks (`run_paths` in `commands/format.rs`):
	// the clamp's warning then precedes the discovery diagnostics on both bins, and it
	// fires on an empty scope too.
	const explicit_jobs = values.jobs === undefined ? undefined : clamp_worker_count(values.jobs);

	const {
		files,
		errors: traversal_errors,
		warnings,
		all_arguments_excluded
	} = discover_files(positionals);
	for (const msg of traversal_errors) {
		eprint(`error: ${msg}\n`);
	}
	// discovery warnings (e.g. the heuristic-shadow no-op) go to stderr but are
	// NOT errors - no effect on the exit code or stdout, so --list/--check output
	// stays clean. Fires in every path mode.
	for (const msg of warnings) {
		eprint(`warning: ${msg}\n`);
	}
	// --list reports the in-scope set and stops - no formatting, and an empty
	// result is a valid answer (exit 0), unlike the format action below which
	// treats "nothing found" as a usage error.
	if (values.list) {
		// One write for the whole listing, as the native CLI does (`run_paths` in
		// `commands/format.rs`): a per-path write re-enters the writer and issues a
		// syscall for each of (potentially thousands of) lines. It also decides what a
		// closed reader costs - `write_fd` goes quiet on `EPIPE` by *catching* it, so a
		// per-path loop pays a throw and a catch once per remaining path, where one
		// write pays one.
		print(join_lines(files));
		if (traversal_errors.length > 0) process.exit(2);
		return;
	}
	// An empty run every argument accounts for - each a named file an ignore rule
	// excluded - is not the error: what a pre-commit hook hands over when only ignored
	// files are staged. An excluded directory argument keeps the error. Mirrors the native
	// `exit_if_nothing_in_scope`.
	if (files.length === 0 && traversal_errors.length === 0 && !all_arguments_excluded) {
		// neutral wording: an empty result can mean "no
		// .ts/.mts/.cts/.js/.mjs/.cjs/.svelte/.css here" *or* "all of them are
		// ignored" (e.g. a target under a gitignored dir), so don't imply a
		// wrong-extension cause. `--list` reports the empty set and exits 0.
		exit_with_error(
			2,
			'Error: No files to format \u2014 no unignored .ts/.mts/.cts/.js/.mjs/.cjs/.svelte/.css files in scope'
		);
	}

	const jobs = resolve_jobs(explicit_jobs, files.length);
	const run = await resolve_route(files, values.check, jobs);
	// a deep file's verdict must not turn on which route ran it: a file whose format ran
	// out of V8's stack on THIS thread is retried in a one-worker pool, whose stack is
	// the larger reservation - whichever route ran here, the pool's own single-thread
	// fallbacks included, which return through `run` too. An overflow inside a pool
	// worker already had that stack, so a retry there could only repeat it
	const outcomes = run.on_main_thread
		? await retry_overflowed_files(files, run.outcomes, values.check)
		: run.outcomes;

	// Buffer the changed-path lines and emit them in one write, matching the
	// native CLI: a per-path write re-locks stdout for each of (potentially
	// thousands of) changed files, which dominates --check on a large
	// unformatted tree. Errors stay per-line on stderr (rare, and stderr is for
	// immediate diagnostics). Both report in sorted-path order - `files` is
	// sorted and `outcomes` is indexed by it, so parallel execution reports
	// exactly what the sequential path does.
	let changed = 0;
	let unchanged = 0;
	let errors = traversal_errors.length;
	const changed_paths = [];
	for (let i = 0; i < files.length; i++) {
		const outcome = outcomes[i];
		if (outcome.kind === 'unchanged') {
			unchanged++;
		} else if (outcome.kind === 'changed') {
			changed++;
			changed_paths.push(files[i]);
		} else {
			errors++;
			eprint(`error: ${quote_path(files[i])}: ${outcome.message}\n`);
		}
	}
	print(join_lines(changed_paths));

	const action = values.check ? 'would change' : 'formatted';
	const error_note = errors > 0 ? `, ${errors} errors` : '';
	eprint(`${changed} ${action}, ${unchanged} unchanged${error_note}\n`);

	if (errors > 0) process.exit(2);
	if (values.check && changed > 0) process.exit(1);
}

/**
 * Format one discovered file, in place unless `check`. The single definition of
 * what a file's outcome is - the sequential path and every worker call it, so
 * the two can't drift on what counts as changed or how an error reads.
 */
function format_one(path, check) {
	let source;
	try {
		source = decode_source(readFileSync(path));
	} catch (error) {
		return { kind: 'error', message: `read failed: ${error_message(error)}` };
	}
	let result;
	const { parser, source_type, dialect } = reading_from_path(path);
	try {
		// TypeScript only; the other two formatters reject a SET key, and the goalless
		// extensions resolve to `undefined`, which reads as the default
		result = FORMATTERS[parser](source, { sourceType: source_type, dialect });
	} catch (error) {
		// A trap (`WebAssembly.RuntimeError` - a parse error is a returned result)
		// is not a per-file failure: a stack overflow (a host stack too small for an
		// input the depth limits accept) leaves `__stack_pointer` where the
		// deep call left it, poisoning the instance so every later file throws
		// `memory access out of bounds` too. That held on BOTH paths - a worker's
		// catch here kept its poisoned instance claiming files, so the parallel
		// run was only ever saved by whichever files the healthy workers drained
		// first. So recover before the next file: `reinstantiate` (WASM engine
		// only; see `recover_engine_suffix`) swaps in a fresh instance from the
		// already-compiled module, and only this file reports an error.
		// A `RangeError` takes the same recovery: V8's own stack overflow strands the
		// instance too (see `recover_engine_suffix`), and any other one costs at most a
		// reinstantiate it did not need.
		if (is_engine_failure(error)) {
			return {
				kind: 'error',
				message: `${error_message(error)}${recover_engine_suffix(error)}`,
				// V8's own stack ran out before the module's: what a pool worker's larger
				// stack may still clear (`retry_overflowed_files`)
				native_stack_overflow: error instanceof RangeError
			};
		}
		return { kind: 'error', message: error_message(error) };
	}
	// a parse failure or a refusal: the file's own, reported by its message and frame alone
	if (!result.ok) return { kind: 'error', message: failure_text(result.error) };
	const formatted = result.code;
	if (formatted === source) return { kind: 'unchanged' };
	if (!check) {
		try {
			writeFileSync(path, formatted);
		} catch (error) {
			return { kind: 'error', message: `write failed: ${error_message(error)}` };
		}
	}
	return { kind: 'changed' };
}

/** A thrown value's message - its own for an `Error`, its string form for anything
 * else, so a non-`Error` throw never reports as `undefined`. The native side always
 * holds a `String` here. */
function error_message(error) {
	return error instanceof Error ? error.message : String(error);
}

/**
 * Whether a throw out of the engine is the engine failing rather than the input being
 * rejected: a WASM trap (`WebAssembly.RuntimeError` - a deep input overran the module's
 * own stack) or V8's `RangeError` (its native stack ran out first). A parse error or a
 * format's refusal is a returned result, never a throw, and the size cap a plain `Error`:
 * neither class. `format_one` reads the same split to recover the engine between files.
 */
function is_engine_failure(error) {
	return error instanceof WebAssembly.RuntimeError || error instanceof RangeError;
}

/** Whether a throw is an output past the JS string ceiling, which says nothing about the
 * input - rather than a trap or a stack overflow (the input's nesting) or the size cap:
 * Node's `ERR_STRING_TOO_LONG`, a plain `Error` the wasm glue's `TextDecoder` raises
 * decoding the engine's wire string, or V8's `Invalid string length` `RangeError`. */
function is_output_ceiling(error) {
	return (
		error?.code === 'ERR_STRING_TOO_LONG' ||
		(error instanceof RangeError && !/call stack/i.test(error_message(error)))
	);
}

/**
 * The line a single-input run - `--content`/`--stdin` (`format_single`), `parse` on any of
 * its three inputs, a file path included (`run_parse`), or `strip` - dies with when the
 * facade returns a failure: `Parse error:` for a source that does not parse (`kind`
 * `'parse'`) or nests past the depth limits (`'too_deep'`), and `Error:` for a format's or a
 * strip's refusal of a source that parses (`'refused'`), as the native CLI splits them
 * (`exit_with_parse_error`).
 */
function result_failure(error) {
	return `${error.kind === 'refused' ? 'Error' : 'Parse error'}: ${failure_text(error)}`;
}

/**
 * A returned failure's text as the native CLI prints it: the one-line `message`, then the
 * `frame` (the `line:col` header with the excerpt, then the caret line) on the lines below.
 */
function failure_text(error) {
	return `${error.message}\n${error.frame}`;
}

/**
 * The line a single-input run dies with when the engine THROWS: `Error:` for a plain
 * `Error` - the size cap, or Node's `ERR_STRING_TOO_LONG` past the string ceiling - with no
 * point; and `Error:` naming the engine for a trap or a stack
 * overflow - the one mode where the message is the whole output, so calling
 * `memory access out of bounds` a parse error blamed the input for the engine's ceiling.
 * No recovery is attempted: the process exits on this line. (On the N-API engine a native
 * overflow is a SIGSEGV that reaches no catch - docs/cli.md#recursion-depth.)
 */
function single_input_failure(error) {
	if (!is_engine_failure(error)) {
		return `Error: ${error_message(error)}`;
	}
	const message = error_message(error);
	// a trap and V8's `Maximum call stack size exceeded` are the input's nesting; the one
	// other `RangeError` the engine can throw - `Invalid string length`, an output past
	// V8's string ceiling - is not, so the nesting clause is stated only for the first two
	return !is_output_ceiling(error)
		? `Error: the engine failed on this input (${message}): it is nested past the engine's stack`
		: `Error: the engine failed on this input (${message})`;
}

/** Format every file on this thread - the path below `WORKER_FILE_THRESHOLD`,
 * and the fallback when a pool can't be brought up. */
function format_files(files, check) {
	return files.map((path) => format_one(path, check));
}

/**
 * Re-run, in a one-worker pool, each file whose format on this thread ran out of V8's own
 * native stack, and put the retried outcomes in place of the failed ones - `outcomes` is
 * indexed by `files`, and is returned.
 *
 * The main thread has ~1 MiB of V8 stack and a pool worker `WORKER_STACK_SIZE_MB`, so a
 * deep file's verdict would otherwise turn on which route the file count picked. A worker reaches
 * the WASM module's own ceiling, whose trap is the same answer on every route. It costs
 * one worker start, paid only when a file overflowed. Deno ignores the stack option, and
 * there the retry reports the error again; Bun ignores it too, but its retry runs wasm
 * code the failed attempt has already warmed, which recursion reaches deeper on
 * (docs/cli.md#recursion-depth). The failed attempt wrote nothing, so no file is written twice.
 */
async function retry_overflowed_files(files, outcomes, check) {
	const retry = [];
	for (let i = 0; i < outcomes.length; i++) {
		if (outcomes[i].native_stack_overflow) retry.push(i);
	}
	if (retry.length === 0) return outcomes;
	// one pass, whatever the pool did: a retry that overflowed again reports that, and a
	// worker death here reads out through the stranded outcomes, cause and all
	const { outcomes: retried } = await format_files_parallel(
		retry.map((i) => files[i]),
		check,
		1
	);
	for (let j = 0; j < retry.length; j++) outcomes[retry[j]] = retried[j];
	return outcomes;
}

/**
 * The process's cgroup CPU quota in whole cores, rounded down - `Infinity` when none
 * is set or none can be read. A transcription of the quota Rust's
 * `available_parallelism` applies on Linux (std's `cgroups::quota`), which the native
 * CLI's `--jobs` ceiling and default width both read. A runtime's
 * `availableParallelism()` may count the affinity mask alone (Node's does where
 * `/proc/self/cgroup` lists a v1 controller first): under a `--cpus` or `CPUQuota=`
 * limit the two bins would then name different ceilings, and this one would size its
 * pool past the quota. Where the count already applies it, a second `min` changes
 * nothing.
 *
 * The process's place in the hierarchy comes from `/proc/self/cgroup`, where a v1
 * entry naming the `cpu` controller wins over the v2 one. The quota is the smallest
 * `limit / period` on the path from that cgroup up to its mount: `cpu.max` under v2
 * (read only when the path holds `cgroup.controllers`, so it really is cgroup2), and
 * `cpu.cfs_quota_us` over `cpu.cfs_period_us` under v1. An unlimited quota (`max`,
 * `-1`) is not a count and sets nothing, and a failed read reads as no quota, so this
 * can only ever lower a count.
 */
function cgroup_cpu_quota() {
	let entries;
	try {
		entries = readFileSync('/proc/self/cgroup', 'utf-8');
	} catch {
		return Infinity; // not Linux, or no procfs
	}
	let group = null;
	for (const line of entries.split('\n')) {
		const fields = line.split(':');
		if (fields.length < 3) continue;
		// the second field lists a v1 hierarchy's controllers, and is empty for v2
		const version = fields[1] === '' ? 2 : fields[1].split(',').includes('cpu') ? 1 : 0;
		// a v1 `cpu` entry already found wins, since it names its controllers
		if (version === 0 || (group !== null && version === 2)) continue;
		// the path, without its leading `/`
		group = { version, path: fields.slice(2).join(':').slice(1) };
	}
	if (group === null) return Infinity;
	return group.version === 2 ? cgroup_v2_quota(group.path) : cgroup_v1_quota(group.path);
}

/** The smallest cgroup v2 `cpu.max` quota from `group` up to the cgroup2 mount at its
 * standard location (file-hierarchy(7); std reads no other). */
function cgroup_v2_quota(group) {
	const mount = '/sys/fs/cgroup';
	const dir = join(mount, group);
	if (!existsSync(join(dir, 'cgroup.controllers'))) return Infinity; // not cgroup2
	return smallest_quota_upward(dir, mount, (level) => {
		const [limit, period] = readFileSync(join(level, 'cpu.max'), 'utf-8').split('\n')[0].split(' ');
		return cgroup_quota_cores(limit, period);
	});
}

/** The smallest cgroup v1 CFS quota from `group` up to its `cpu` controller's mount
 * (the first of `cgroup_v1_mounts` that holds the group). */
function cgroup_v1_quota(group) {
	for (const [mount, path] of cgroup_v1_mounts(group)) {
		const dir = join(mount, path);
		if (!existsSync(dir)) continue; // guessed the mount wrong
		return smallest_quota_upward(dir, mount, (level) =>
			cgroup_quota_cores(
				readFileSync(join(level, 'cpu.cfs_quota_us'), 'utf-8').trim(),
				readFileSync(join(level, 'cpu.cfs_period_us'), 'utf-8').trim()
			)
		);
	}
	return Infinity;
}

/** The smallest quota `read_level` reads from `dir` up to `mount` inclusive, one level at
 * a time - the shape both of std's cgroup walks take. A level whose files cannot be read
 * sets nothing (a cgroup2 root has no `cpu.max`). */
function smallest_quota_upward(dir, mount, read_level) {
	let quota = Infinity;
	for (let level = dir; level === mount || level.startsWith(`${mount}/`); level = dirname(level)) {
		try {
			quota = Math.min(quota, read_level(level));
		} catch {
			// nothing readable at this level
		}
	}
	return quota;
}

/** Where a cgroup v1 `cpu` controller may be mounted, each paired with `group`
 * re-rooted under it: the two paths cgroups(7) names, then the first matching
 * `/proc/self/mountinfo` entry - read only once both guesses miss, and trimmed for a
 * bind mount of a subtree. */
function* cgroup_v1_mounts(group) {
	yield ['/sys/fs/cgroup/cpu', group];
	yield ['/sys/fs/cgroup/cpu,cpuacct', group];
	let mountinfo;
	try {
		mountinfo = readFileSync('/proc/self/mountinfo', 'utf-8');
	} catch {
		return;
	}
	for (const line of mountinfo.split('\n')) {
		// `id parent major:minor root mount-point options... - fstype source super-options`
		const items = line.trim().split(' ');
		if (items.length < 7) continue;
		const [root, mount_point] = [items[3], items[4]];
		if (items.at(-3) !== 'cgroup' || !items.at(-1).split(',').includes('cpu')) continue;
		if (!root.startsWith('/')) return;
		const sub = root.slice(1);
		// a bind mount whose bound subtree does not hold this process's cgroup
		if (sub !== '' && group !== sub && !group.startsWith(`${sub}/`)) continue;
		yield [mount_point, group.slice(sub.length).replace(/^\//, '')];
		return;
	}
}

/** `limit / period` in whole cores, or `Infinity` when either is not a count (an
 * unlimited `max` or `-1`) or the period is zero. */
function cgroup_quota_cores(limit, period) {
	// `usize::from_str` takes an optional leading `+`, which the mirror takes too
	if (!/^\+?\d+$/.test(limit ?? '') || !/^\+?\d+$/.test(period ?? '')) return Infinity;
	return Number(period) > 0 ? Math.floor(Number(limit) / Number(period)) : Infinity;
}

/** Logical and physical CPU counts. The logical count is the one the native CLI
 * reads - the affinity mask capped by the cgroup CPU quota (`cgroup_cpu_quota`,
 * floored at one core as std floors it). The SMT width is one read of
 * `thread_siblings_list`, not one per CPU; anywhere that read fails - every
 * non-Linux platform included - it reads 1 and physical degrades to logical,
 * so the topology can only ever lower a worker count, never raise it. */
function cpu_topology() {
	// read once per process: the clamp and the default width both ask, and the answer
	// is a handful of sysfs/cgroupfs reads that never change under a run
	if (cpu_topology_cache !== undefined) return cpu_topology_cache;
	let logical;
	try {
		logical = Math.min(availableParallelism(), Math.max(1, cgroup_cpu_quota()));
	} catch {
		cpu_topology_cache = { logical: 1, physical: 1 };
		return cpu_topology_cache;
	}
	let siblings = 1;
	try {
		siblings = cpu_list_len(
			readFileSync('/sys/devices/system/cpu/cpu0/topology/thread_siblings_list', 'utf-8')
		);
	} catch {
		// unreadable (not Linux, or a kernel without the topology sysfs) - no SMT cap
	}
	cpu_topology_cache = {
		logical,
		physical: Math.max(1, Math.floor(logical / Math.max(1, siblings)))
	};
	return cpu_topology_cache;
}

/**
 * Worker count when `--jobs` is not given, clamped to the file count.
 *
 * Deliberately **not** the native CLI's `min(logical, ceil(1.5 x physical))`.
 * That rule assumes the pool arrives on an otherwise idle machine, and neither
 * engine here does - measured on a 6-physical-core machine over outline's
 * 1648-file tree, both peak well below it and *regress* past their peak:
 *
 * | engine | 1 | 2 | 3 | 4 | 6 | 9 | 12 |
 * | --- | --- | --- | --- | --- | --- | --- | --- |
 * | WASM  | 1.00x | 1.31x | **1.40x** | 1.37x | 1.32x | 1.21x | 1.14x |
 * | N-API | 1.00x | 1.34x | 1.64x | 1.82x | **1.90x** | 1.69x | 1.46x |
 *
 * The two knees have different causes, so they get different rules rather than
 * one fitted number:
 *
 * - **WASM - half the physical cores, because V8 already took the other half.**
 *   Wasm tier-up is itself multithreaded and starts before the first worker
 *   exists: at `--jobs 1` the process already runs at 2.39x CPU/wall, and
 *   tier-up accounts for 3.07G of the run's 8.34G instructions. Format workers
 *   are therefore competing with TurboFan, not filling idle cores. (With
 *   `node --liftoff-only` the same pool scales to 2.31x at 6 workers - which is
 *   the measurement, not an option: the flag can't be set from inside the
 *   process, and Bun has no equivalent.)
 * - **N-API - the physical cores, and no more.** No compiler thread to compete
 *   with (CPU/wall at `--jobs 1` is 1.02), so it scales cleanly to the core
 *   count. It still falls short of the native binary's 1.5x rule because this
 *   driver reads and decodes each file in JS, and that allocation pressure is
 *   per-worker GC the Rust pool never pays.
 */
function default_jobs() {
	const { logical, physical } = cpu_topology();
	return IS_WASM_ENGINE ? Math.max(1, Math.floor(physical / 2)) : Math.min(logical, physical);
}

/** One CPU index, or `undefined` if the field isn't a bare integer. Not
 * `Number()`, which reads the empty string as 0 - a trailing comma would then
 * count as a sibling. Mirrors Rust's `parse::<usize>()`, which rejects it. */
function cpu_index(field) {
	return /^\s*\+?\d+\s*$/.test(field) ? Number.parseInt(field, 10) : undefined;
}

/** Length of a Linux CPU-list string (`"0-1"`, `"0,6"`, `"0-3,8-11"`, `"0"`).
 * Any malformed field contributes 0, so a surprise format degrades to "no SMT"
 * rather than to a bogus width. Mirrors the native `cpu_list_len`. */
function cpu_list_len(list) {
	let total = 0;
	for (const part of list.trim().split(',')) {
		// split at the FIRST `-` only, as the native `split_once` does: `0-3-5` is then a
		// low end and a malformed high end, worth 0, where a full split read it as 0-3
		const dash = part.indexOf('-');
		const [lo, hi] = dash === -1 ? [part, undefined] : [part.slice(0, dash), part.slice(dash + 1)];
		const low = cpu_index(lo);
		if (low === undefined) continue;
		if (hi === undefined) {
			total += 1;
			continue;
		}
		const high = cpu_index(hi);
		if (high !== undefined && high >= low) total += high - low + 1;
	}
	return total;
}

/**
 * Format `files` by the route `jobs` picks: a pool of `jobs` workers, or - for a width
 * of 1 - this thread, on the WASM engine alone. On the N-API engine a width of 1 is
 * still a pool, of one worker: the main thread runs on whatever stack Node inherited
 * (~1 MiB of V8 stack over the process's own), a pool worker on the reserved
 * `WORKER_STACK_SIZE_MB`, and a native overflow is a SIGSEGV that reaches no catch,
 * so a deep file's verdict turned on how many OTHER files the tree held, and a run that
 * died that way had already rewritten every file ahead of it, having printed none of
 * them. The WASM engine has no such route dependence: its overflow is a trap the file's
 * own catch contains (`format_one`), and V8's own overflow is retried in a worker
 * (`retry_overflowed_files`). One worker's startup on a one-file run is what the
 * native CLI pays too, which formats on a sized thread on every route.
 */
async function resolve_route(files, check, jobs) {
	// nothing in scope (every argument excluded, or a walk that only errored): no worker
	// is brought up to claim nothing, as the native collected route spawns none
	if (files.length === 0) return { outcomes: [], on_main_thread: true };
	if (jobs > 1 || !IS_WASM_ENGINE) return format_files_parallel(files, check, jobs);
	return { outcomes: format_files(files, check), on_main_thread: true };
}

/**
 * How many workers to actually spawn: 1 means "stay on this thread". `explicit` is
 * the `--jobs` value already held to the machine's ceiling (`clamp_worker_count`),
 * or `undefined` when the flag was not given.
 *
 * `WORKER_FILE_THRESHOLD` governs the **default** only. An explicit `--jobs N`
 * bypasses it at any file count - the user asked, and an explicit width is also
 * the only way to compare the parallel and sequential paths at a fixed size,
 * which is what calibrating the threshold and `default_jobs` took (every size
 * that calibration uses sits far under the ceiling `clamp_worker_count` holds
 * the flag to).
 *
 * Both forms clamp to the file count (a worker with no file to claim is pure
 * startup cost) and to a floor of 1, so `--jobs 0` means the same as `--jobs 1`,
 * the native clamp, on both its routes (`run_paths` in `commands/format.rs`).
 */
function resolve_jobs(explicit, file_count) {
	if (explicit === undefined) {
		return file_count < WORKER_FILE_THRESHOLD ? 1 : clamp_jobs(default_jobs(), file_count);
	}
	return clamp_jobs(explicit, file_count);
}

/** A worker count clamped to what there is work for, floored at 1. */
function clamp_jobs(jobs, file_count) {
	return Math.max(1, Math.min(jobs, file_count));
}

/**
 * Hold an explicit `--jobs` to `MAX_WORKERS_PER_LOGICAL_CPU` per logical CPU,
 * mirroring the native `clamp_worker_count` - same ceiling, same message, said
 * out loud when it bites and never silently.
 *
 * The native ceiling is about address space and task slots; neither is what
 * bites here. A worker is a whole V8 isolate - ~13 MB resident on either
 * engine, where the native worker's reservation is lazily committed and costs
 * ~none - so an unbounded width walks up the machine's *memory* instead, and
 * the file-count clamp is no bound on exactly the trees large enough to
 * matter: measured on a 12-logical-CPU / 16 GB machine, a 1,300-file tree at
 * full width peaked at 787 live threads and 5.2 GB for a run the default
 * width finishes 29x sooner. Past the wall the end state is the kernel's OOM
 * kill - a SIGKILL with zero output that no catch survives - where a thread
 * the OS refuses (EAGAIN) throws and narrows the pool gracefully. That
 * narrowing stays; this bound exists for the wall that refuses nothing until
 * it kills.
 */
function clamp_worker_count(requested) {
	// `requested` is `usize_from_str`'s BigInt, compared and printed as one: the warning
	// restates what argh prints - the parsed `usize`, so `+5` and `005` read `5` - and a
	// Number rounds past 2^53, where `--jobs 18446744073709551615` would print `...552000`.
	const ceiling = cpu_topology().logical * MAX_WORKERS_PER_LOGICAL_CPU;
	if (requested > BigInt(ceiling)) {
		eprint(`warning: --jobs ${requested} exceeds this machine's ceiling; using ${ceiling}\n`);
		return ceiling;
	}
	return Number(requested);
}

/**
 * Format `files` across `jobs` worker threads, returning outcomes indexed by
 * `files`.
 *
 * Work is claimed dynamically rather than partitioned up front: every worker
 * takes the next unclaimed index off one shared counter, so a slow file holds
 * up only itself. That mirrors the native pool's claim-by-index design, and for
 * the same reason - a static split strands whole workers behind one large file.
 *
 * A pool that cannot be brought up at all falls back to this thread - whether
 * `new Worker` refused, or every worker died before claiming a file (a torn
 * install whose worker-side import or init rejects: construction succeeds and
 * the death arrives as an `error` event). A worker that dies mid-run does not:
 * every index left unfilled surfaces as an error carrying the death's reason,
 * because turning one worker's death into a silent "unchanged" would report a
 * clean run over files nobody formatted. A dying worker still posts what it
 * finished (see `run_format_worker`), and the pool waits for each worker's
 * `exit`, which Node emits only once that batch is delivered, so "unfilled" means
 * genuinely unformatted rather than "claimed by the worker that died" - and a
 * death that left nothing unfilled (one that died before claiming, while the
 * others drained the list) only narrowed the pool, which is a warning, as a
 * refused spawn is: the native rule is that a thread the OS will not give
 * narrows the pool and never fails the run.
 *
 * Returns `{outcomes, on_main_thread}` - the latter true when the pool never ran and
 * this thread formatted everything, the one case a main-thread stack overflow among
 * the outcomes can still be retried on a worker's larger stack.
 */
async function format_files_parallel(files, check, jobs) {
	const outcomes = new Array(files.length);
	// one Int32 the workers bump with Atomics - the whole hand-off, since the
	// file list itself never changes once discovery is done
	const cursor = new Int32Array(new SharedArrayBuffer(4));
	// Every worker gets the identical payload - the cursor is what makes them
	// take different work. `wasm_module` is `undefined` on the N-API path, which
	// is exactly the signal a worker reads to load `./index.js` instead of the
	// wasm `./worker` entry.
	const worker_data = { wasm_module: engine.wasm_module, files, check, cursor };
	const workers = [];
	for (let i = 0; i < jobs; i++) {
		try {
			workers.push(
				new Worker(new URL(import.meta.url), {
					workerData: worker_data,
					resourceLimits: { stackSizeMb: WORKER_STACK_SIZE_MB }
				})
			);
		} catch (error) {
			// A worker starts claiming the moment it is constructed, so once ANY
			// came up, falling back to this thread would re-format files that are
			// already done - reporting them "unchanged" when they changed. A
			// narrower pool is not a problem: the cursor is shared, so however few
			// workers exist between them drain the whole list.
			if (workers.length > 0) {
				eprint(`warning: only ${workers.length} of ${jobs} format workers started\n`);
				break;
			}
			eprint(
				`warning: could not start format workers (${error_message(error)}); formatting on one thread\n`
			);
			return { outcomes: format_files(files, check), on_main_thread: true };
		}
	}

	const worker_errors = [];
	await Promise.all(
		workers.map(
			(worker) =>
				new Promise((resolve) => {
					worker.on('message', (results) => {
						for (const { index, outcome } of results) outcomes[index] = outcome;
					});
					worker.on('error', (error) => {
						// Held rather than printed, because what a death means depends on
						// what the pool did: if no worker claimed a file this thread
						// formats everything and the deaths are the reason its warning
						// gives; otherwise the sweep below decides, by whether any index
						// went unreported.
						worker_errors.push(error_message(error));
					});
					// Only `exit` settles a worker: Node delivers every message a worker
					// posted before it emits `exit`, but not before `error` - an uncaught
					// throw reaches this thread on another channel than `postMessage`,
					// so a dying worker's batch may land after its `error`. Settling
					// there would sweep the batch's files as unformatted.
					worker.on('exit', () => resolve());
				})
		)
	);

	// The pool came up and then every worker died before claiming anything - the
	// cursor never moved, so no file was touched. This thread is the floor under the
	// pool here as it is under a refused spawn (the native `spawn_pool`'s callers
	// drain on the calling thread when it comes up empty); the sweep below would
	// instead report every file as unformatted and exit 2 having done no work. A
	// cursor that moved means a worker may have written, and then the sweep is the
	// honest answer.
	if (Atomics.load(cursor, 0) === 0) {
		// one reason per distinct death, as the native `could not start format workers`
		// warning carries its error - a pool of identical failures says it once
		const why = worker_errors.length > 0 ? ` (${[...new Set(worker_errors)].join('; ')})` : '';
		eprint(`warning: no format worker ran${why}; formatting on one thread\n`);
		return { outcomes: format_files(files, check), on_main_thread: true };
	}
	// Every index nobody reported is a file a death left unformatted, and each is its
	// own error carrying the deaths' reasons (one per distinct death; a worker that
	// throws still posts what it finished, so these are genuinely unformatted files).
	// A death that stranded nothing narrowed the pool and the others drained the list:
	// said as a warning, since every file was formatted, and counted as nothing.
	const why = [...new Set(worker_errors)].join('; ');
	let stranded = 0;
	for (let i = 0; i < outcomes.length; i++) {
		if (outcomes[i] !== undefined) continue;
		stranded++;
		outcomes[i] = {
			kind: 'error',
			message:
				why === '' ? 'not formatted (worker failed)' : `not formatted (worker failed: ${why})`
		};
	}
	if (stranded === 0 && worker_errors.length > 0) {
		eprint(
			`warning: ${worker_errors.length} of ${workers.length} format workers failed (${why}); the others formatted every file\n`
		);
	}
	return { outcomes, on_main_thread: false };
}

/**
 * The worker role: claim indices off the shared cursor until the list is
 * exhausted, then report every outcome in one message. Batching the report
 * keeps the message count at one per worker instead of one per file - the
 * results are tiny and the main thread has nothing to do with them until every
 * worker is done.
 *
 * The `finally` is what makes batching free of its usual cost. Reporting only
 * at the end would mean a worker that dies mid-run loses the files it *did*
 * finish along with the ones it didn't, and in place-formatting mode those were
 * already written - the run would claim a file wasn't formatted when it was on
 * disk. Posting on the way out of the throw keeps the accounting honest without
 * a per-file message: the send is enqueued before the exception propagates, so
 * the parent gets the partial batch before the worker's `exit`, which is what
 * the pool settles on (the `error` event may land on either side of it; the
 * package test pins the batch against `exit` by spawning this file as a worker
 * with a cursor `Atomics.add` rejects). A termination this `finally`
 * never runs - a heap OOM, a kill - still loses the batch, and there the
 * conservative over-report is the right answer anyway. (A Node worker carries its
 * own old-gen cap, 2048 MiB, whether or not `resourceLimits` is passed - the pool
 * passes `stackSizeMb` alone and Node fills the rest with those same defaults, so
 * it neither sets nor moves the heap limit - and exceeding it arrives as an
 * `ERR_WORKER_OUT_OF_MEMORY` `error` event rather than killing the process. The
 * parent survives it; the batch does not, since the worker is terminated before
 * the `finally` can post.)
 */
function run_format_worker() {
	const { files, check, cursor } = workerData;
	const results = [];
	try {
		for (;;) {
			const index = Atomics.add(cursor, 0, 1);
			if (index >= files.length) break;
			results.push({ index, outcome: format_one(files[index], check) });
		}
	} finally {
		parentPort.postMessage(results);
	}
}

function run_parse({ values, positionals }, PARSERS) {
	refuse_conflicting_inputs(values, positionals);
	const flag_parser = values.parser;
	// --source-type and --dialect are validated upfront (exit 2) like the native CLI; they
	// only affect the TypeScript parser.
	const source_type = resolve_source_type(values.source_type);
	const flag_dialect = resolve_dialect(values.dialect);
	// The parser is settled - and both flags graded against it - before the input
	// is read, whichever arm picks it, as the native `InputArgs::parser_type` orders it: a
	// `--stdin` this turns away never waits on its writer, and a file arm's refusal does
	// not turn on whether the file exists. One arm at most is named, conflicting inputs
	// having been refused above.
	let parser;
	// a file's extension settles its dialect unless `--dialect` names one; `--content` and
	// `--stdin` with none are TypeScript
	let dialect;
	let path;
	if (values.content !== undefined) {
		if (flag_parser === undefined) {
			exit_with_error(2, 'Error: --content requires --parser <svelte|typescript|css>');
		}
		parser = flag_parser;
	} else if (values.stdin) {
		if (flag_parser === undefined) {
			exit_with_error(2, 'Error: --stdin requires --parser <svelte|typescript|css>');
		}
		parser = flag_parser;
	} else if (positionals.length > 0) {
		path = positionals[0];
		// A directory is refused by name ahead of the parser choice, as the native
		// `InputArgs::parser_type` refuses it: this command reads one file, and the read
		// below would report `EISDIR` under a message that calls it one.
		let is_dir = false;
		try {
			is_dir = statSync(path).isDirectory();
		} catch {
			// not there, or unreadable: the read below reports it
		}
		if (is_dir) {
			exit_with_error(2, `Error: ${quote_path(path)}: is a directory (one file is expected)`);
		}
		if (flag_parser === undefined) {
			// The path's extension picks the parser, so it must be one tsv handles: the
			// dispatch has no unknown arm, and a `.md` would otherwise parse as
			// TypeScript and report a syntax error about prose. Same check, same message
			// as `format <file>` and the native `InputArgs::parser_type`; an explicit
			// `--parser` is the override.
			const unsupported = unsupported_extension_error(path);
			if (unsupported !== undefined) {
				exit_with_error(2, `Error: ${unsupported}`);
			}
		}
		// the source type stays the flag's: a parse reads an unset one as a module, which is
		// what the extensions that settle one say
		({ parser, dialect } = reading_from_path(path, flag_parser));
	} else {
		exit_with_error(2, 'Error: No input provided. Use a file path, --content, or --stdin');
	}
	refuse_flags_language(parser, source_type, flag_dialect);
	dialect = flag_dialect ?? dialect;

	// the read, from the one arm named above (`InputArgs::read`)
	let input;
	if (values.content !== undefined) {
		input = values.content;
	} else if (values.stdin) {
		input = read_stdin();
	} else {
		try {
			input = decode_source(readFileSync(path));
		} catch (error) {
			exit_with_error(2, `Error: Error reading file ${quote_path(path)}: ${error_message(error)}`);
		}
	}

	// The output is the span-only tree the engine's tape decodes to, stringified with the two
	// values JSON cannot hold spelled as the wire spells them (`wire_value`): byte for
	// byte the native CLI's wire, since the decoder builds each object in the wire's key
	// order and the wire writer spells every number in ECMAScript's own `Number::toString`
	// form, emits no integer-like keys (so V8's key reordering never fires), and escapes
	// exactly what `JSON.stringify` escapes. The package test pins the equality on both
	// bins, `--pretty`'s tab indent included. --locations adds per-node `loc` (svelte also
	// `name_loc`) through the facade's `{locations: true}`, which the decoder builds in the
	// loc wire's key order (`loc` after `end`, `name_loc` after `name`) - so it is the native
	// CLI's `--locations` wire byte for byte too, whose `loc` its Rust emitter writes;
	// orthogonal to --source-type (the source type drives the TS parser), so they compose.
	// The engine call and the serialization are caught apart: a throw out of the first is the
	// engine's (or the input's), one out of the second is this process's own JS failing on a
	// tree the engine produced fine - reported as the engine's, it would blame the input.
	let result;
	try {
		result = PARSERS[parser](input, {
			locations: values.locations,
			sourceType: source_type,
			dialect
		});
	} catch (error) {
		// a trap or stack overflow is the input's nesting, a failed parse as the native depth
		// refusal is (1); an output past the JS string ceiling is no verdict on the input (2)
		exit_with_error(is_output_ceiling(error) ? 2 : 1, single_input_failure(error));
	}
	if (!result.ok) exit_with_error(1, result_failure(result.error));
	let json;
	try {
		json = stringify_tree(result.ast, values.pretty);
	} catch (error) {
		exit_with_error(2, serialization_failure(error));
	}
	print(`${json}\n`);
}

/**
 * A decoded tree's value as the JSON wire spells it: the two values the npm tree holds where
 * JSON cannot - a BigInt literal's `bigint` and a regex literal's `RegExp` (or `null`, where this
 * host could not construct one), acorn's own in-memory values - back to the wire's decimal digits
 * and `{}`. Every other value is itself.
 *
 * @param {any} holder - the object `key` is read from
 * @param {string} key
 * @param {unknown} value
 * @returns {unknown}
 */
function wire_value(holder, key, value) {
	if (key !== 'value' || holder === null || typeof holder !== 'object') return value;
	if (holder.type !== 'Literal') return value;
	if (typeof value === 'bigint') return String(value);
	return holder.regex !== undefined ? {} : value;
}

/**
 * `wire_value` as `JSON.stringify`'s replacer, its holder the call's `this`.
 * @this {any}
 * @param {string} key
 * @param {unknown} value
 */
function wire_replacer(key, value) {
	return wire_value(this, key, value);
}

/**
 * `JSON.stringify(tree, wire_replacer, pretty ? '\t' : undefined)`, byte for byte, on a tree of
 * any depth.
 * `JSON.stringify` can recurse once per nesting level on the JS stack, which a tree the
 * engine's own stack handled can outgrow (the N-API engine parses on the native stack, past
 * where the JS one ends), so a call-stack `RangeError` falls back to `stringify_iteratively`,
 * which keeps its frames on the heap. Only that error does: any other is the serialization's own failure.
 *
 * @param {unknown} tree - a decoded parse tree
 * @param {boolean} pretty - indent with tabs, as `--pretty` does
 * @returns {string}
 */
function stringify_tree(tree, pretty) {
	try {
		return JSON.stringify(tree, wire_replacer, pretty ? '\t' : undefined);
	} catch (error) {
		if (!(error instanceof RangeError && /call stack/i.test(error_message(error)))) throw error;
	}
	return stringify_iteratively(tree, pretty);
}

/**
 * `stringify_tree`'s output for a parse tree, written from an explicit stack, every value read
 * through `wire_value` as the replacer reads it: each primitive and
 * each key through `JSON.stringify` itself (its escapes, its number spellings, `null` for a
 * non-finite number), the brackets, separators and - for `pretty` - the newlines and tab indents
 * here, as `JSON.stringify(tree, null, '\t')` lays them out. An object's keys are its
 * `Object.keys` order, the order `JSON.stringify` walks; a key whose value `JSON.stringify` drops
 * (`undefined`, a function, a symbol) is dropped, and such an array item reads `null`. A parse
 * tree holds no `toJSON` and no cycle, the two things this does not model.
 *
 * @param {unknown} tree
 * @param {boolean} pretty
 * @returns {string}
 */
function stringify_iteratively(tree, pretty) {
	/** @type {Array<string>} */
	const out = [];
	/** @type {Array<{value: any, keys: Array<string> | null, i: number, depth: number}>} */
	const stack = [];
	const dropped = (v) => v === undefined || typeof v === 'function' || typeof v === 'symbol';
	const indent = (depth) => (pretty ? `\n${'\t'.repeat(depth)}` : '');
	/** Write `value`: a primitive at once, an object or array by opening its frame. */
	const write = (value, depth) => {
		if (value === null || typeof value !== 'object') {
			out.push(JSON.stringify(value));
			return;
		}
		if (Array.isArray(value)) {
			if (value.length === 0) out.push('[]');
			else {
				out.push('[');
				stack.push({ value, keys: null, i: 0, depth });
			}
			return;
		}
		const keys = Object.keys(value).filter((key) => !dropped(value[key]));
		if (keys.length === 0) out.push('{}');
		else {
			out.push('{');
			stack.push({ value, keys, i: 0, depth });
		}
	};
	write(tree, 0);
	while (stack.length > 0) {
		const frame = /** @type {(typeof stack)[number]} */ (stack.at(-1));
		const length = frame.keys === null ? frame.value.length : frame.keys.length;
		if (frame.i === length) {
			stack.pop();
			out.push(indent(frame.depth), frame.keys === null ? ']' : '}');
			continue;
		}
		out.push(frame.i === 0 ? indent(frame.depth + 1) : `,${indent(frame.depth + 1)}`);
		let item;
		if (frame.keys === null) {
			item = frame.value[frame.i];
			if (dropped(item)) item = null;
		} else {
			const key = frame.keys[frame.i];
			out.push(JSON.stringify(key), pretty ? ': ' : ':');
			item = wire_value(frame.value, key, frame.value[key]);
		}
		frame.i++;
		write(item, frame.depth + 1);
	}
	return out.join('');
}

/**
 * `tsv strip` - the type strip on one input, mirroring the native `StripCommand`: every
 * argument graded before anything is read (more than one input, a path beside
 * `--source-type`, a directory, an extension the strip does not take, a `--source-type`
 * naming neither goal), then the one input named, then the facade's `strip_typescript`,
 * whose result object this turns into the native exit codes and lines - the code to stdout verbatim
 * (nothing with `--check`), a parse error as `Parse error:` exit 2, a refusal as
 * `Error: cannot strip ...` exit 1. What the facade throws (the size cap, an engine
 * failure) is `single_input_failure`'s, exit 2. Usage errors exit 2.
 */
function run_strip({ values, positionals }) {
	refuse_conflicting_inputs(values, positionals);
	const path = positionals[0];
	if (path !== undefined) {
		// a path's goal is its extension's, as `format` reads it: refused in `format`'s words
		if (values.source_type !== undefined) {
			exit_with_error(
				2,
				"Error: --source-type applies to --content/--stdin; a file path's goal is its extension's (.mjs/.mts a module, any other JS/TS extension the module grammar retried as a script)"
			);
		}
		let is_dir = false;
		try {
			is_dir = statSync(path).isDirectory();
		} catch {
			// not there, or unreadable: the read below reports it
		}
		if (is_dir) {
			exit_with_error(2, `Error: ${quote_path(path)}: is a directory (one file is expected)`);
		}
		// `tsv_discover::unstrippable_extension_error`, restated by hand: the binding
		// exports no strip policy (the `format` refusal it does export names a different list)
		if (!STRIPPABLE_EXTENSIONS.some((ext) => has_extension_ignoring_case(path, ext))) {
			const reason = JS_EXTENSIONS.some((ext) => has_extension_ignoring_case(path, ext))
				? 'a JS file has no types to strip'
				: 'unsupported file extension';
			exit_with_error(
				2,
				`Error: ${quote_path(path)}: ${reason} (tsv strip handles ` +
					`${STRIPPABLE_EXTENSIONS.map((ext) => `.${ext}`).join(', ')})`
			);
		}
	}
	// a `.mts` is a module by name and takes no retry
	const source_type =
		resolve_source_type(values.source_type) ??
		(path === undefined ? undefined : source_type_from_extension(path));
	let input;
	if (values.content !== undefined) {
		input = values.content;
	} else if (values.stdin) {
		input = read_stdin();
	} else if (path !== undefined) {
		try {
			input = decode_source(readFileSync(path));
		} catch (error) {
			exit_with_error(2, `Error: Error reading file ${quote_path(path)}: ${error_message(error)}`);
		}
	} else {
		exit_with_error(2, 'Error: No input provided. Use a file path, --content, or --stdin');
	}
	let result;
	try {
		result = engine.strip_typescript(input, { sourceType: source_type });
	} catch (error) {
		exit_with_error(2, single_input_failure(error));
	}
	if (result.ok) {
		if (!values.check) print(result.code);
	} else {
		// a refusal is the strip's verdict, exit 1; a parse or depth failure is exit 2
		exit_with_error(result.error.kind === 'refused' ? 1 : 2, result_failure(result.error));
	}
}

/**
 * The line `parse` dies with when serializing a tree the engine returned throws - never the
 * input's fault, and never the engine's (an output past the JS engine's string length, say;
 * depth is no such failure, `stringify_tree` serializing any tree the engine returns). Exit 2,
 * trouble running the command: the input parsed, so the verdict code 1 would misreport it.
 */
function serialization_failure(error) {
	return `Error: failed to serialize the parsed tree (${error_message(error)})`;
}

/**
 * Write to a fd synchronously, surviving a **non-blocking pipe**.
 *
 * Sync is the requirement: `process.stdout.write` is async on pipes, so a
 * `process.exit` right after it truncates output. But a bare
 * `writeFileSync(fd, text)` is only safe while the fd stays BLOCKING, and this
 * CLI takes that away from itself - spawning the worker pool initializes the
 * parent's `process.stdout`/`stderr` (the workers' stdio is piped through it),
 * which flips the fd to non-blocking. A full pipe then makes the very next
 * write throw `EAGAIN`, which nothing caught: `tsv format .` into `head`,
 * `less`, `grep` or a CI log collector died with a Node stack trace and a
 * half-written path, AFTER having already rewritten files on disk - so the
 * report of what changed was lost while the changes were not. Only large trees
 * hit it, because only they spawn workers and only they fill a pipe.
 *
 * So: loop over `writeSync`, honor partial writes, sleep 1 ms and retry on
 * `EAGAIN` (a spin would burn a core against a consumer as slow as a human
 * scrolling `less`), and go quiet on `EPIPE` - the consumer closed, which is
 * what `| head` is, and the conventional answer there is to stop, not to
 * throw.
 */
function write_fd(fd, text) {
	const buf = Buffer.from(text, 'utf-8');
	let offset = 0;
	while (offset < buf.length) {
		let written;
		try {
			written = writeSync(fd, buf, offset);
		} catch (error) {
			if (error.code === 'EAGAIN') {
				Atomics.wait(WRITE_BACKOFF, 0, 0, 1);
				continue;
			}
			if (error.code === 'EPIPE') return;
			fail_write(fd, error);
		}
		// a zero-byte write would never advance the loop: the native `WriteZero`, fatal
		// there too
		if (written === 0) fail_write(fd, new Error('wrote zero bytes'));
		offset += written;
	}
}

/** Any other write error - a full disk - aborts loudly, as the native `cli::out`
 * panics: the message on stderr, then the exit status of the shipped binary's abort
 * (`panic = "abort"`, SIGABRT, 134) and never a verdict code - an uncaught throw
 * exited 1 here, which reads as `--check`'s would-change. The message is a
 * best-effort write, since stderr may be the fd that failed. */
function fail_write(fd, error) {
	try {
		writeSync(2, `failed printing to ${fd === 1 ? 'stdout' : 'stderr'}: ${error_message(error)}\n`);
	} catch {
		// nowhere left to say it
	}
	process.exit(134);
}

/** Synchronous stdout write. */
function print(text) {
	write_fd(1, text);
}

/** Synchronous stderr write. */
function eprint(text) {
	write_fd(2, text);
}

/** Print `message` as one stderr line and exit with `code` - the shape every
 * argument refusal and single-input failure takes, mirroring the native
 * `cli::out::exit_with_error`. The message is printed verbatim (the caller spells
 * its own `Error:` / `Parse error:` prefix, as the native command does). */
function exit_with_error(code, message) {
	eprint(`${message}\n`);
	process.exit(code);
}

/** An argh early exit as the native `main` prints it: argh's own output, the `Run tsv
 * --help` pointer, exit 2 (a usage error). */
function exit_argh(output) {
	exit_with_error(2, `${output}\nRun tsv --help for more information.`);
}

/** Read all of stdin, exiting 2 on failure - a read error, in every command, as the
 * native CLI exits. */
function read_stdin() {
	try {
		return decode_source(read_fd_to_end(0));
	} catch (error) {
		exit_with_error(2, `Error: Error reading from stdin: ${error.message}`);
	}
}

/** Read `fd` to EOF, waiting out `EAGAIN` as `write_fd` does. Whether fd 0 blocks
 * belongs to the open file description this process shares with its parent, and a
 * Node parent that opens its own piped `process.stdin` flips it to non-blocking
 * under the child - where `readFileSync(0)` throws the moment the pipe is
 * momentarily empty, reporting a slow writer as a read error. The same rule the
 * native `Input::from_stdin` holds. */
function read_fd_to_end(fd) {
	const chunks = [];
	const chunk = Buffer.allocUnsafe(64 * 1024);
	for (;;) {
		let n;
		try {
			n = readSync(fd, chunk, 0, chunk.length, null);
		} catch (error) {
			if (error.code === 'EAGAIN') {
				Atomics.wait(WRITE_BACKOFF, 0, 0, 1);
				continue;
			}
			// `EINTR` has no arm: libuv retries it inside the sync fs call, where the native
			// reader loops on `Interrupted` itself
			if (error.code === 'EOF') break;
			throw error;
		}
		if (n === 0) break;
		chunks.push(Buffer.from(chunk.subarray(0, n)));
	}
	return Buffer.concat(chunks);
}

/**
 * Decode source bytes as **strict** UTF-8, mirroring Rust's `read_to_string`,
 * which is what the native CLI reads every file and stdin with, and which
 * REFUSES invalid bytes rather than repairing them.
 *
 * Node's `readFileSync(path, 'utf-8')` does the opposite: it substitutes
 * U+FFFD for every invalid sequence and hands back a string that looks fine.
 * On the format path that is not a wrong message, it is DATA LOSS - a `.ts`
 * file holding one stray byte inside a string literal still parses after the
 * substitution, so the formatter writes the repaired text back over the
 * author's file and reports `1 formatted`, exit 0, where the native CLI
 * refuses and leaves the bytes alone. `read_ignore_file` below has always
 * decoded strictly for the same reason; the source path is where it costs
 * more.
 *
 * The decoder is `UTF8_STRICT` (declared with the module state, which is why it
 * keeps a BOM). The thrown message is Rust's own wording, so every caller's
 * existing `${error.message}` interpolation reproduces the native text byte for
 * byte.
 */
function decode_source(buf) {
	try {
		return UTF8_STRICT.decode(buf);
	} catch (error) {
		// only a decoding refusal (a `TypeError`) is the bytes' fault; a `RangeError` for
		// a valid file past V8's string length is not, and must not be blamed on them
		if (!(error instanceof TypeError)) throw error;
		throw new Error('stream did not contain valid UTF-8');
	}
}

/** Read an ignore file: its content, or `undefined` - silently for ENOENT (missing,
 * or raced away after the listing), with a non-fatal warning for any other failure,
 * so a present-but-unreadable file is never silently dropped. Which file a
 * directory's override layer is read from was decided by PRESENCE before this read
 * (`override_layer_content`), so an unreadable `.formatignore` still shadows its sibling. **Strict UTF-8** (`decode_source`) to match
 * Rust's `read_to_string` - Node's `readFileSync(path, 'utf-8')` would lossily
 * replace invalid bytes, silently applying a mangled ignore file the native CLI
 * drops - and, for invalid UTF-8, the same failure text, so that warning reads
 * identically on both bins (the native one interpolates the `read_to_string` error,
 * whose wording `decode_source` reproduces). Any OTHER read failure carries each
 * runtime's own wording (`EACCES: permission denied, open '...'` here, `Permission
 * denied (os error 13)` natively), as the traversal errors do - the parity
 * contract covers the decision, not those texts. Mirrors the native
 * `read_ignore_file`. */
function read_ignore_file(path, warnings) {
	try {
		return decode_source(readFileSync(path));
	} catch (error) {
		if (error.code === 'ENOENT') return undefined;
		warnings.push(
			`could not read ${quote_path(path)} (${runtime_error_text(error)}); its ignore rules are not applied`
		);
		return undefined;
	}
}

/**
 * A filesystem error's text beside a path the diagnostic already names: Node's own
 * message with the `, open '<path>'` / `, scandir '<path>'` tail it appends taken off,
 * since that path is the one the line spells (quoted) already - the code and
 * description stay (`EACCES: permission denied`), this runtime's wording as sanctioned
 * (docs/cli.md#multi-file-formatting). One strip for every such line, so the unreadable
 * ignore file and the unreadable directory read alike.
 */
function runtime_error_text(error) {
	return error_message(error).replace(/, \w+ '.*'$/s, '');
}

/** Whether `path` names an ignore file: a regular file, reached through a symlink
 * the way reading it is - a directory of that name holds no rules (reading it would
 * fail with EISDIR and warn about rules that were never there), and a dangling link
 * is absent. The one presence rule both walks apply, mirroring the native
 * `is_ignore_file`: the ancestor preload probes with it, and the descent asks it of
 * a listing entry that is a symlink. */
function is_ignore_file(path) {
	try {
		return statSync(path).isFile();
	} catch {
		return false;
	}
}

/** How an in-tree `.gitignore` is present, by git's rule rather than `is_ignore_file`'s:
 * `'symlink'` for a symbolic link - git does not follow one in a working tree and applies
 * none of its rules, so the walk warns and treats it as a file whose rules could not be
 * read - `'file'` for a regular file, and `'absent'` otherwise. Asked without following
 * the link; a listing's own entry type answers the same question for the descent. Mirrors
 * the native `GitignorePresence`. */
function gitignore_presence(path) {
	try {
		const stat = lstatSync(path);
		if (stat.isSymbolicLink()) return 'symlink';
		return stat.isFile() ? 'file' : 'absent';
	} catch {
		return 'absent';
	}
}

/** The nearest ancestor of `start` (inclusive) holding a `.git` entry (dir or
 * file) - the repo root - or null if there is no git tree above `start`.
 * Mirrors the native `find_repo_root`. */
function find_repo_root(start) {
	let dir = start;
	for (;;) {
		if (existsSync(join(dir, '.git'))) return dir;
		const parent = dirname(dir);
		if (parent === dir) return null; // filesystem root
		dir = parent;
	}
}

/** The filesystem root above `start` (`/` on posix). The format-root fallback
 * outside a git repo, so the `.formatignore` walk spans the whole path and the
 * cwd never enters. Mirrors the native `filesystem_root`. */
function filesystem_root(start) {
	let dir = start;
	for (;;) {
		const parent = dirname(dir);
		if (parent === dir) return dir;
		dir = parent;
	}
}

/** `abs` relative to `format_root` as a `/`-joined string (empty for
 * `format_root` itself). Returns null only in the degenerate case where `abs`
 * is not under `format_root`, which the boundary resolution never produces (the
 * format root is always an ancestor-or-self of the root). Mirrors the native
 * `path_to_rel` over a `strip_prefix`. */
function rel_under(format_root, abs) {
	const rel = path_relative(format_root, abs);
	if (rel === '') return '';
	if (rel === '..' || rel.startsWith(`..${sep}`) || isAbsolute(rel)) return null;
	// `path.relative` hands back a normalized path - no `.` or empty component - so
	// the split alone spells it; the split is the platform's (`\` is a filename byte on
	// posix, and a file named `a\b.ts` must reach the matcher as one segment, as it does
	// on the native CLI). `path_components` is the other normalizer here, for ORDER,
	// and keeps a head `.` this must not
	return split_path_components(rel).join('/');
}

/** Directories from `format_root` (inclusive) down to `leaf` (inclusive),
 * shallowest first. Mirrors the native `ancestor_chain`. */
function ancestor_chain(format_root, leaf) {
	const chain = [];
	let dir = leaf;
	for (;;) {
		chain.push(dir);
		if (dir === format_root) break;
		const parent = dirname(dir);
		if (parent === dir) break;
		dir = parent;
	}
	chain.reverse();
	return chain;
}

/**
 * Expand files and directories into a sorted, deduplicated list of files to
 * format, mirroring the native `discover_files`: root args are validated
 * upfront (any bad one fails the run with exit 2 - one that resolves to neither
 * a file nor a directory, or a *file* whose extension tsv doesn't format),
 * a named file or directory is bounded by the ignore files alone (one a rule excludes
 * is skipped, with the warning `excluded_argument_warning` calls for, and
 * `all_arguments_excluded` says whether every argument was such a file), a named file is
 * held to its extension first, and directories recurse with the extension filter.
 * Symlinks inside directories are not followed. Traversal errors below a valid root
 * are non-fatal and returned for reporting. See `collect_root` for the
 * gitignore-aware ignore semantics.
 */
function discover_files(paths) {
	const stats = paths.map((path) => {
		try {
			return statSync(path);
		} catch {
			return null;
		}
	});
	// Both argument errors, reported together. The extension check applies only to
	// *file* args (a directory is a scope, filtered by the walk).
	// one policy stack for the whole pass, not one wasm object per file argument (a
	// pre-commit hook names hundreds)
	const bad = with_arg_policy((policy) =>
		paths
			.map((path, i) => {
				if (stats[i]?.isDirectory()) return undefined;
				if (stats[i]?.isFile()) return unsupported_extension_error(path, policy);
				return `${quote_path(path)}: not a file or directory`;
			})
			.filter((message) => message !== undefined)
	);
	if (bad.length > 0) {
		for (const message of bad) eprint(`error: ${message}\n`);
		process.exit(2);
	}

	// canonical cwd so it compares cleanly with canonicalized roots below; null when it
	// cannot be resolved (a deleted working directory, where `process.cwd()` itself
	// throws), which only a relative path argument, a root or a file, ever asks for.
	// Mirrors the native `seed`.
	let cwd = null;
	try {
		cwd = realpathSync(process.cwd());
	} catch {
		// left null - see collect_root
	}

	let files = [];
	const errors = [];
	const warnings = [];
	// every file argument is graded in one scope, moved from each one's directory to the
	// next's rather than rebuilt per directory. Mirrors the native `seed`.
	const file_scope = new_file_scope();
	let excluded_files = 0;
	for (let i = 0; i < paths.length; i++) {
		if (stats[i].isFile()) {
			// the extension check is the validation's above, already applied
			if (collect_file(paths[i], cwd, file_scope, files, errors, warnings)) {
				excluded_files++;
			}
		} else {
			// whether the directory argument is a symbolic link is what the matcher grades
			// it by (`collect_root`); a symlinked directory a rule excludes counts as an
			// excluded file argument, as the matcher graded it. Mirrors the native
			// `classify_args`
			let symlink = false;
			try {
				symlink = lstatSync(paths[i]).isSymbolicLink();
			} catch {
				// raced away after the stat above; the walk reports it
			}
			if (collect_root(paths[i], symlink, cwd, files, errors, warnings)) {
				excluded_files++;
			}
		}
	}
	free_file_scope(file_scope);
	files.sort(compare_paths);
	// exact duplicates (the same spelling twice) drop by adjacency in the sorted list
	const sorted = files;
	files = sorted.filter((path, i) => path !== sorted[i - 1]);
	if (roots_can_overlap(paths, stats)) {
		const seen = new Set();
		files = files.filter((path) => {
			let canonical;
			try {
				canonical = realpathSync(path);
			} catch {
				canonical = path;
			}
			if (seen.has(canonical)) return false;
			seen.add(canonical);
			return true;
		});
	}
	// both channels sorted and deduped, as the native `discover_into` does: overlapping
	// roots re-walk the shared subtree, so the same unreadable path or pruned directory
	// would otherwise report twice - and count twice in the summary's error total
	return {
		files,
		errors: sort_dedup(errors),
		warnings: sort_dedup(warnings),
		all_arguments_excluded: paths.length > 0 && excluded_files === paths.length
	};
}

/** Whether two of `paths` can yield the same file, which is when the canonical dedup
 * above must run - mirroring the native `roots_can_overlap`: a file argument among
 * them (it can repeat, or sit under a directory root), or one canonical directory
 * root an ancestor-or-self of another. Disjoint roots can't share a file (the walk
 * follows no symlink), so `tsv format src lib` pays one `realpathSync` per root, not
 * per file. `stats` is the argument check's one classification; a `realpathSync`
 * failure after it is a race and reads as "may overlap". */
function roots_can_overlap(paths, stats) {
	if (paths.length < 2) return false;
	if (stats.some((stat) => stat.isFile())) return true;
	const roots = [];
	for (const path of paths) {
		try {
			roots.push(realpathSync(path));
		} catch {
			return true;
		}
	}
	return roots.some((a, i) => roots.some((b, j) => i !== j && rel_under(a, b) !== null));
}

/** `lines` sorted with exact duplicates removed (the strings are byte-identical only
 * for the same underlying failure, so this collapses repeats without hiding a
 * distinct one), in the order the native `Vec<String>` sort gives - code points
 * (`compare_code_points`), which a plain `sort()` is not. */
function sort_dedup(lines) {
	lines.sort(compare_code_points);
	return lines.filter((line, i) => line !== lines[i - 1]);
}

/**
 * String order by code point - the order UTF-8 bytes sort in, which is what the
 * native bin sorts paths and diagnostics by (`path_sort_key`, `Vec<String>`). JS's
 * own `<` compares UTF-16 code units, and the two disagree exactly where a surrogate
 * meets a unit at or above U+E000: an astral-plane character (U+10000 and up, two
 * units from U+D800) sorts above every BMP one by code point but below U+E000..U+FFFF
 * by unit - so a name starting U+1F600 (an emoji) would list ahead of one starting
 * U+FF10 (a fullwidth digit) here and behind it natively. At the first unit the two
 * strings differ on, `codePointAt` reads the whole character a surrogate pair encodes (a lone surrogate reads as itself, which is also what its
 * WTF-8 bytes sort as), and a shared prefix sorts first, as its bytes do.
 */
function compare_code_points(a, b) {
	const len = Math.min(a.length, b.length);
	for (let i = 0; i < len; i++) {
		if (a.charCodeAt(i) !== b.charCodeAt(i)) return a.codePointAt(i) - b.codePointAt(i);
	}
	return a.length - b.length;
}

/** `paths` as one newline-terminated block - the shape both bulk stdout writes
 * take, so a listing and a changed-path report cannot drift apart - each line one
 * path as `quote_path` spells it. */
function join_lines(paths) {
	let block = '';
	for (const path of paths) block += `${quote_path(path)}\n`;
	return block;
}

/**
 * A path as a diagnostic or a listing spells it - `tsv_discover::quote_path`, restated
 * by hand (as `clamp_worker_count` is) for the paths cli.js names itself; the warnings
 * the binding builds arrive quoted already. Verbatim, unless the path holds a control
 * character (U+0000-U+001F, U+007F) or a double quote, in which case the whole path is
 * wrapped in double quotes and C-escaped the way git prints such a path under
 * `core.quotePath=false`: `\a` `\b` `\t` `\n` `\v` `\f` `\r` `\"` `\\` by name, any
 * other control character as three octal digits, everything else as itself. A backslash
 * escapes inside a quoted path but never triggers the quoting - every Windows path holds
 * one - so a quoted path unquotes as git's does and a plain path prints as it is. One
 * rule so a warning naming a path stays one line and a `--list` line stays readable by
 * whatever reads `git ls-files`: a line beginning with `"` is quoted, any other names
 * the file exactly. Over code units, which agrees with the native bytes on every
 * character the rule touches (all ASCII).
 */
function quote_path(path) {
	if (!/[\x00-\x1f\x7f"]/.test(path)) return path;
	let quoted = '"';
	for (const ch of path) {
		switch (ch) {
			case '\x07':
				quoted += '\\a';
				break;
			case '\b':
				quoted += '\\b';
				break;
			case '\t':
				quoted += '\\t';
				break;
			case '\n':
				quoted += '\\n';
				break;
			case '\v':
				quoted += '\\v';
				break;
			case '\f':
				quoted += '\\f';
				break;
			case '\r':
				quoted += '\\r';
				break;
			case '"':
				quoted += '\\"';
				break;
			case '\\':
				quoted += '\\\\';
				break;
			default:
				quoted +=
					ch < ' ' || ch === '\x7f' ? `\\${ch.charCodeAt(0).toString(8).padStart(3, '0')}` : ch;
		}
	}
	return `${quoted}"`;
}

/**
 * The override layer one directory contributes, read by the precedence both walks
 * share: `.formatignore` whenever present (every level, in or out of a repo);
 * inside a repo, a `.prettierignore` is the drop-in fallback at every level
 * (hierarchical, like `.formatignore`), used solely when no *sibling*
 * `.formatignore` is present. Precedence is by PRESENCE, not readability - a
 * present-but-unreadable `.formatignore` still shadows: read_ignore_file warns and
 * yields no rules rather than silently falling through to `.prettierignore`.
 *
 * A shadowed `.prettierignore` is warned about here too (decision + text from
 * Rust, single source of truth with the native CLI), at whichever directory the
 * shadow sits - the ancestor preload and the descent both reach this, so the
 * warning fires whether the shadowing directory is walked or only preloaded. One
 * statement of the ladder, mirroring the native `override_layer_content`; the two
 * callers differ only in how presence was learned (a listing, or an `is_ignore_file` probe).
 *
 * `dir` is the directory's ABSOLUTE path - an ancestor as preloaded, a walked
 * directory as `collect_recursive`'s `dir_abs` - never an argument spelling: the one
 * spelling its ignore files are read by and its diagnostics name it by, whichever root
 * or spelling reached it, so overlapping roots (`tsv format . sub`, `tsv format . ./`)
 * report one warning rather than one per spelling. Mirrors the native `override_layer_content`.
 * @returns {{content: string, prettierignore: boolean} | null} the layer's content and
 *   whether it was read from `.prettierignore`, or null for no layer
 */
function override_layer_content(
	dir,
	has_formatignore,
	has_prettierignore,
	in_repo,
	stack,
	warnings
) {
	const warning = stack.prettierignore_shadowed_warning(
		dir,
		in_repo,
		has_prettierignore,
		has_formatignore
	);
	if (warning !== undefined) warnings.push(warning);
	let prettierignore;
	if (has_formatignore) prettierignore = false;
	else if (in_repo && has_prettierignore) prettierignore = true;
	else return null;
	const content = read_ignore_file(
		join(dir, prettierignore ? PRETTIERIGNORE_FILE : FORMATIGNORE_FILE),
		warnings
	);
	return content === undefined ? null : { content, prettierignore };
}

/** Push a `override_layer_content` layer onto `stack` at `anchor`, as the file it was read
 * from - the file a warning about one of its rules names. Mirrors the native
 * `OverrideLayer::push_onto`. */
function push_override_layer(stack, anchor, layer) {
	if (layer.prettierignore) stack.push_prettierignore(anchor, layer.content);
	else stack.push_formatignore(anchor, layer.content);
}

/**
 * Load `stack` with the ignore layers of `dirs` - a directory root's ancestors, from
 * `format_root` down to its parent (`collect_root`), reading nothing inside one a rule
 * excludes (`push_dir_layers`), which puts the root out of scope - returning whether the
 * build-output heuristic is still on below them (no `.gitignore` among them was read).
 * Mirrors the native `preload_ancestors`.
 */
function preload_ancestors(stack, dirs, format_root, warnings) {
	let heuristic_active = true;
	for (const dir of dirs) {
		if (push_dir_layers(stack, dir, format_root, warnings)?.gitignore) {
			heuristic_active = false;
		}
	}
	return heuristic_active;
}

/**
 * Push the ignore layers of `dir` - a directory no listing is held for - onto `stack`,
 * anchored relative to `format_root`, returning which layers it pushed, or `null`,
 * reading nothing, when a rule in the layers already pushed excludes `dir`, itself or
 * through an ancestor: the walk prunes such a directory without listing it, so it never
 * reads - nor warns about - the ignore files inside, and a named file's quiet skip
 * depends on that. The one preload a named path gets, for a directory root's ancestors
 * (`preload_ancestors`) and for each directory a file argument's scope moves into
 * (`enter_file_scope`); `stack` must already hold what this pushed for every ancestor of
 * `dir`. Mirrors the native `push_dir_layers`.
 *
 * The gate is all this adds to `push_layers`, which the descent reaches too: the preload
 * differs from a walked directory only in PROBING for the files a listing would have
 * named (`probe_ignore_presence`).
 * @returns {{overrides: boolean, gitignore: boolean} | null}
 */
function push_dir_layers(stack, dir, format_root, warnings) {
	const anchor = rel_under(format_root.path, dir) ?? '';
	if (stack.is_ignored(anchor, true)) return null;
	const { in_repo } = format_root;
	return push_layers(stack, dir, anchor, in_repo, probe_ignore_presence(dir, in_repo), warnings);
}

/**
 * Which of one directory's ignore files are there, probed a file at a time - what a
 * directory no listing is held for costs. `.formatignore` and `.prettierignore` take the
 * descent's own rule (is_ignore_file), `.gitignore` git's (gitignore_presence).
 *
 * Outside a repo `.prettierignore` is left false unprobed: nothing reads it there but the
 * target root's heads-up, which only the descent raises - and outside a repo the format
 * root is the FILESYSTEM root, so an ancestor chain is long enough that a stat per level
 * is worth not paying. Mirrors the native `IgnorePresence::probe`.
 * @returns {{formatignore: boolean, prettierignore: boolean, gitignore: string}}
 */
function probe_ignore_presence(dir, in_repo) {
	return {
		formatignore: is_ignore_file(join(dir, FORMATIGNORE_FILE)),
		prettierignore: in_repo && is_ignore_file(join(dir, PRETTIERIGNORE_FILE)),
		gitignore: in_repo ? gitignore_presence(join(dir, GITIGNORE_FILE)) : 'absent'
	};
}

/**
 * Push one directory's ignore layers onto `stack` at `anchor`, returning which it pushed:
 * the single statement of the ladder both walks run, so a preload and a descent cannot
 * drift on it.
 *
 * The override layer first (override_layer_content, which also warns about a `.prettierignore` its
 * sibling shadows), then the `.gitignore`, which pushes only from a regular file: a
 * symlinked one git does not follow and an unreadable one has no rules to apply, so both
 * warn and push nothing - leaving the build-output heuristic on for the subtree, which
 * the warning is what makes visible. Nothing here is gated on `in_repo` beyond what
 * override_layer_content gates itself: outside a repo `presence.gitignore` is already
 * `'absent'`, by the rule each caller read it with.
 *
 * `dir` is the directory's ABSOLUTE path - the one spelling its ignore files are read by
 * and every ignore-file diagnostic names it by, whichever root or argument spelling
 * reached it (see override_layer_content). Mirrors the native `push_layers`.
 * @returns {{overrides: boolean, gitignore: boolean}}
 */
function push_layers(stack, dir, anchor, in_repo, presence, warnings) {
	const pushed = { overrides: false, gitignore: false };
	const layer = override_layer_content(
		dir,
		presence.formatignore,
		presence.prettierignore,
		in_repo,
		stack,
		warnings
	);
	if (layer !== null) {
		push_override_layer(stack, anchor, layer);
		pushed.overrides = true;
	}
	// the path is built only in the two arms that need it - most directories have no
	// `.gitignore`, and outside a repo none is ever read
	if (presence.gitignore === 'symlink') {
		warnings.push(stack.gitignore_symlink_warning(join(dir, GITIGNORE_FILE)));
	} else if (presence.gitignore === 'file') {
		const content = read_ignore_file(join(dir, GITIGNORE_FILE), warnings);
		if (content !== undefined) {
			stack.push_gitignore(anchor, content);
			pushed.gitignore = true;
		}
	}
	return pushed;
}

/** Take back off `stack` what one `push_layers` put on it - a traversal unwinding out of
 * a directory, or a file scope popping back to a shallower one. `pushed` may be the
 * `null` `push_dir_layers` returns for a directory a rule excludes, which pushed nothing.
 * Mirrors the native `PushedLayers::pop_from`. */
function pop_layers(stack, pushed) {
	if (pushed?.overrides) stack.pop_override();
	if (pushed?.gitignore) stack.pop_gitignore();
}

/**
 * A named path made absolute: canonicalized, or (when it will not canonicalize)
 * resolved lexically as the native `absolutize` does (`resolve` settles `.` and `..`, and
 * asks the process for no cwd: an absolute path needs none, and a relative one is joined
 * onto the `cwd` already held). `null` is a relative path with no working directory to
 * join it onto, which the caller refuses (`unresolvable_root_error`): taken as named, it
 * would anchor on no format root and read none of its ancestors' ignore files. Mirrors
 * the native `absolute_named_path`.
 */
function absolute_named_path(path, cwd) {
	// Graded where it was typed: the parent canonicalized (so `..` and a linked ancestor
	// resolve once) and the path's own name kept, so a symlink argument is bounded by
	// the rules at its own path, as git and prettier read it, not where it points. A
	// path with no name of its own (`.`, `..`, a root) resolves whole. Mirrors the native
	// `absolute_named_path`; the dedup across overlapping arguments still keys on the
	// canonical path.
	const split = lexical_split(path);
	try {
		if (split === null) return realpathSync(path);
		if (split.parent === '') {
			// a bare name sits in the working directory, canonical already
			if (cwd === null) throw new Error('no working directory');
			return join(cwd, split.name);
		}
		return join(realpathSync(split.parent), split.name);
	} catch {
		if (isAbsolute(path)) return path_resolve(path);
		return cwd === null ? null : path_resolve(cwd, path);
	}
}

/** A path's own name and the parent it sits in, as Rust's `Path::file_name` and
 * `Path::parent` read them: trailing separators and `.` steps drop (so `sub/.` names
 * `sub`), a bare name's parent is `''` (the working directory), and a path with no
 * name of its own - `.`, `..`, a root, a drive - is `null`. */
function lexical_split(path) {
	const raw = split_path_components(path);
	let end = raw.length;
	while (end > 0 && (raw[end - 1] === '' || raw[end - 1] === '.')) end--;
	if (end === 0) return null;
	const name = raw[end - 1];
	// a drive letter alone (`C:`, `C:\`) has no name of its own - on Windows, where the
	// separator split reads it as one component; on posix `a:` is a name like any other
	if (name === '..' || (sep === '\\' && /^[A-Za-z]:$/.test(name))) return null;
	const parent_parts = raw.slice(0, end - 1);
	if (parent_parts.length === 0) {
		// a drive-relative `C:x` sits in `C:`, the drive's current directory - which is
		// what Rust's `canonicalize` of that parent resolves to as well
		const drive = sep === '\\' ? /^([A-Za-z]:)(.+)$/.exec(name) : null;
		return drive === null ? { parent: '', name } : { parent: drive[1], name: drive[2] };
	}
	// a leading empty component is the root: `['', 'x']` sits in `/`; a lone drive letter
	// is that drive's root, `C:\` (`C:` alone would be its current directory instead)
	let parent;
	if (parent_parts.every((c) => c === '')) parent = sep;
	else if (sep === '\\' && parent_parts.length === 1 && /^[A-Za-z]:$/.test(parent_parts[0]))
		parent = parent_parts[0] + sep;
	else parent = parent_parts.join(sep);
	return { parent, name };
}

/**
 * The format root above `dir` - `{path, in_repo}`: inside a git repo the repo root (a
 * hard stop - nothing above it is read), where `.gitignore` is consulted and a warning
 * names a path relative to it; outside one the filesystem root (so an ancestor
 * `.formatignore` is honored), where `.gitignore` is not consulted and a warning names a
 * path absolutely. One value for the two facts, read off it (`in_repo`, `loose_root_of`)
 * rather than carried beside each other. Mirrors the native `FormatRoot::of`.
 */
function format_root_of(dir) {
	const repo_root = find_repo_root(dir);
	return repo_root === null
		? { path: filesystem_root(dir), in_repo: false }
		: { path: repo_root, in_repo: true };
}

/** Whether two format roots are one root. */
function same_format_root(a, b) {
	return a !== null && b !== null && a.path === b.path && a.in_repo === b.in_repo;
}

/** The format root's display path where a warning names a path absolutely - outside a
 * git repo, where the root is the filesystem root - and `undefined` inside one. Mirrors
 * the native `FormatRoot::loose_root`. */
function loose_root_of(format_root) {
	return format_root.in_repo ? undefined : format_root.path;
}

/**
 * The ignore scope file arguments are graded in: the layers from a format root down
 * through the directory the latest file argument sat in. Each argument moves it to its
 * own directory (`enter_file_scope`) - popping back to the two directories' common
 * ancestor and pushing down - so an ignore file above many named files is read and parsed
 * once, and none inside a directory a rule excludes is read at all (`push_dir_layers`,
 * whose `null` a directory's `pushed` holds then, as does every one below it). The caller
 * frees it (`free_file_scope`). Mirrors the native `FileScope`.
 */
function new_file_scope() {
	return { format_root: null, stack: null, dirs: [] };
}

/** Move `scope` to `dir`, a file argument's canonical directory. Mirrors the native
 * `FileScope::enter`. */
function enter_file_scope(scope, dir, warnings) {
	if (scope.dirs.length > 0 && scope.dirs[scope.dirs.length - 1].dir === dir) return;
	const format_root = format_root_of(dir);
	if (!same_format_root(format_root, scope.format_root)) {
		free_file_scope(scope);
		scope.format_root = format_root;
		scope.stack = new IgnoreStack();
		scope.dirs = [];
	}
	const chain = ancestor_chain(format_root.path, dir);
	let shared = 0;
	while (
		shared < scope.dirs.length &&
		shared < chain.length &&
		scope.dirs[shared].dir === chain[shared]
	) {
		shared++;
	}
	while (scope.dirs.length > shared) {
		pop_layers(scope.stack, scope.dirs.pop().pushed);
	}
	for (const level of chain.slice(shared)) {
		scope.dirs.push({
			dir: level,
			pushed: push_dir_layers(scope.stack, level, format_root, warnings)
		});
	}
}

/** Free `scope`'s stack, if it has one. */
function free_file_scope(scope) {
	if (scope.stack !== null) free_ignore_stack(scope.stack);
	scope.stack = null;
}

/**
 * One file argument: into `files` unless an ignore rule excludes it - through an ancestor
 * directory or at the file itself, as it would exclude the file from the walk that
 * reached it - in which case it is skipped, with the warning the rule's file calls for
 * (`excluded_argument_warning`, which keeps a `.formatignore` or `.prettierignore` rule's
 * skip quiet). Returns whether a rule excluded it. The safety nets and the build-output
 * heuristic never apply: they prune what a walk discovers, and the caller named this
 * file. The scope is the file's canonical directory's, resolved as a directory root's is,
 * and moved there from the previous file argument's (`enter_file_scope`). Mirrors the
 * native `collect_file`.
 */
function collect_file(path, cwd, scope, files, errors, warnings) {
	const file_abs = absolute_named_path(path, cwd);
	if (file_abs === null) {
		errors.push(unresolvable_root_error(path));
		return false;
	}
	enter_file_scope(scope, dirname(file_abs), warnings);
	const rel = rel_under(scope.format_root.path, file_abs) ?? '';
	if (!scope.stack.is_ignored(rel, false)) {
		files.push(path);
		return false;
	}
	const warning = scope.stack.excluded_argument_warning(
		path,
		rel,
		false,
		loose_root_of(scope.format_root)
	);
	if (warning !== undefined) warnings.push(warning);
	return true;
}

/**
 * Set up the ignore evaluation for one directory `root`, then recurse. Inside a
 * git repo the format root is the repo root (a hard stop - nothing above it is
 * read, so `--check` is reproducible); outside one it's the filesystem root (so
 * an ancestor `.formatignore` is honored). Preloads the `IgnoreStack` for the
 * ancestor chain from there down: `.formatignore` at each level (and, inside a
 * repo, a `.prettierignore` it shadows per-directory), and `.gitignore` at each
 * level when in a repo. Mirrors the native `collect_root`.
 */
function collect_root(root, symlink, cwd, files, errors, warnings) {
	const root_abs = absolute_named_path(root, cwd);
	if (root_abs === null) {
		errors.push(unresolvable_root_error(root));
		return false;
	}
	const format_root = format_root_of(root_abs);

	const stack = new IgnoreStack();
	// `root` relative to the format root (always an ancestor-or-self of it, so
	// never null); '' means `root` *is* the format root
	const base_rel = rel_under(format_root.path, root_abs) ?? '';

	// preload the ancestors *above* `root` (format root -> `root`'s parent). `root`
	// and everything below reads its own ignore files in collect_recursive from
	// the listing it already fetches, so an ignore-file-free subtree costs no
	// speculative opens; `root` is excluded here to avoid reading its ignores
	// twice. Ancestors above `root` aren't listed, so they keep the direct open.
	const heuristic_active = preload_ancestors(
		stack,
		ancestor_chain(format_root.path, root_abs).slice(0, -1),
		format_root,
		warnings
	);

	// A named root is bounded by the ignore files alone, gated once with the full
	// ancestor-walking matcher: a root a rule excludes - through an ancestor (`tsv format
	// build/sub` with a gitignored `build/`) or at itself - puts nothing under it in
	// scope, and the run says so. The recursion's leaf-only query (is_ignored_leaf, inside
	// classify_dir/should_format_file) is exact only once an entry's ancestors are
	// cleared, which this gate also secures for `root`. The safety nets and the
	// build-output heuristic grade neither the root nor its ancestors, in either regime:
	// they prune what a walk discovers, and the caller named this directory. A symlink to
	// a directory is walked as one but graded by the matcher as git grades it - a link,
	// which a directory-only rule (`foo/`) does not match and a warning's re-include names
	// as a file (`!/foo`) - and one a rule excludes counts as an excluded FILE argument
	// (the returned boolean), since it was graded as one. Mirrors the native collect_root.
	const matcher_dir = !symlink;
	if (stack.is_ignored(base_rel, matcher_dir)) {
		const warning = stack.excluded_argument_warning(
			root,
			base_rel,
			matcher_dir,
			loose_root_of(format_root)
		);
		if (warning !== undefined) warnings.push(warning);
		free_ignore_stack(stack);
		return symlink;
	}

	collect_recursive(
		root,
		root_abs,
		base_rel,
		true,
		format_root,
		stack,
		heuristic_active,
		files,
		errors,
		warnings
	);
	// freed deterministically (both exits) rather than left to GC: a wasm-backed
	// handle finalized after a trap-triggered `reinstantiate` would hold a
	// pointer into the discarded instance, and the registry's guard then leaks
	// it - freeing here keeps discovery handle-clean before formatting can trap.
	// (A throw out of discovery aborts the run before any format call, so no
	// leaked registration can ever meet a reinstantiated engine.)
	free_ignore_stack(stack);
	return false;
}

/** A path's components, split on either separator spelling where the platform
 * has two. `\` is a legal filename byte on posix, so it counts only on Windows,
 * mirroring Rust's `is_sep_byte`. */
function split_path_components(path) {
	return sep === '\\' ? path.split(/[/\\]/) : path.split('/');
}

/** Does `path` already end in a separator? Same platform rule as
 * `split_path_components` - the `PathBuf::push` test for whether a separator
 * must be inserted. */
function ends_with_sep(path) {
	return path.endsWith('/') || (sep === '\\' && path.endsWith('\\'));
}

/** A path's components spelled as Rust's `Path::components()` yields them: a
 * leading separator is the root component (its own spelling, `/`), a `.`
 * survives only at the head, and every other `.` and empty component (a
 * doubled or trailing separator) is normalized away - so `t//b/y.ts`,
 * `t/./b/y.ts` and `t/b/y.ts` are one sequence. What `compare_paths` orders;
 * the emitted paths keep the argument's spelling, this only decides their order.
 * A Windows UNC path's two leading separators fold to one root component where
 * Rust reads a single `Prefix`, which, like the drive-prefix caveat on
 * `compare_paths`, reaches the same verdict for every pair sharing that root. */
function path_components(path) {
	const raw = split_path_components(path);
	const components = [];
	for (let i = 0; i < raw.length; i++) {
		const c = raw[i];
		if (c === '') {
			if (i === 0 && raw.length > 1) components.push(sep);
		} else if (c !== '.' || i === 0) {
			components.push(c);
		}
	}
	return components;
}

/** Component-wise path ordering matching the native CLI's `path_sort_key` - a
 * separator splits components (normalized by `path_components`, so a doubled
 * or `.` step in the argument's spelling moves nothing), each compares by its
 * own spelling (the root as `/`, `.` and `..` as written), and a shorter
 * prefix sorts first, so `a/y.ts` precedes `a-b/x.ts` (plain string order
 * would invert them: `-` < `/`). Components compare by code point
 * (`compare_code_points`), the order the native key's UTF-8 bytes give, so an
 * astral-plane name orders the same on both bins. A Windows path's drive
 * prefix rides along as one leading component where Rust splits it into
 * `Prefix` + `RootDir`, which reaches the same verdict for every pair sharing
 * a root. */
function compare_paths(a, b) {
	if (a === b) return 0;
	const as = path_components(a);
	const bs = path_components(b);
	const len = Math.min(as.length, bs.length);
	for (let i = 0; i < len; i++) {
		if (as[i] !== bs[i]) return compare_code_points(as[i], bs[i]);
	}
	return as.length - bs.length;
}

function collect_recursive(
	dir,
	// `dir`'s absolute path - the spelling its ignore files are read by and every
	// ignore-file diagnostic names it by (see override_layer_content); `dir` keeps the
	// argument's spelling for the paths the walk emits
	dir_abs,
	dir_rel,
	is_target_root,
	// the format root: whether it is a git repo (`.gitignore` is read only then) and what
	// a warning names a path by (`loose_root_of`). Mirrors the native `Walk::walk_dir`
	format_root,
	stack,
	heuristic_active,
	files,
	errors,
	warnings
) {
	const { in_repo } = format_root;
	// Entry names come back decoded: a name that is not UTF-8 is spelled with U+FFFD, which
	// names nothing on disk, so such a file reports `read failed` where the native walk
	// keeps the bytes and formats it (docs/cli.md#multi-file-formatting, "A non-UTF-8 file
	// NAME"). A deliberate, permanent split: Node hands the bytes back only as Buffers
	// (`encoding: 'buffer'`), which would have to travel as a second path type from here
	// through the ignore-file reads, the sort, the canonical-path dedup (`realpathSync`
	// resolves a Buffer path through its lossy spelling and fails), the worker handoff and
	// the report - for a name no published repo holds.
	let entries;
	try {
		entries = readdirSync(dir, { withFileTypes: true });
	} catch (error) {
		// named by the absolute path, as every ignore-file warning names its directory, so
		// `tsv format t ./t` reports an unreadable `t/locked` once, not once per spelling,
		// which is also why the tail Node appends comes off (`runtime_error_text`): that
		// path is the argument's spelling
		errors.push(`${quote_path(dir_abs)}: read_dir failed: ${runtime_error_text(error)}`);
		return;
	}
	// Single pass over the listing for the ignore-file presence flags this dir
	// needs, rather than a scan per name; `readdir` order is arbitrary so there's
	// nothing to short-circuit on. An ignore file's content is still opened only
	// when present (below). Mirrors the native `Walk::walk_dir`.
	const presence = { formatignore: false, prettierignore: false, gitignore: 'absent' };
	for (const e of entries) {
		if (e.name === GITIGNORE_FILE) {
			// `.gitignore` takes git's presence rule (gitignore_presence), which the
			// listing's own entry type answers: a link is not followed
			if (in_repo) {
				presence.gitignore = e.isSymbolicLink() ? 'symlink' : e.isFile() ? 'file' : 'absent';
			}
			continue;
		}
		if (e.name !== FORMATIGNORE_FILE && e.name !== PRETTIERIGNORE_FILE) continue;
		// the preload's presence rule (is_ignore_file): a listing's file type does not
		// follow a symlink, so only a link costs the stat that asks what it points at
		if (!e.isFile() && !(e.isSymbolicLink() && is_ignore_file(join(dir_abs, e.name)))) continue;
		if (e.name === FORMATIGNORE_FILE) presence.formatignore = true;
		else presence.prettierignore = true;
	}
	// the ladder itself is push_layers, shared with the ancestor preload
	// (push_dir_layers) - this path differs only in having read presence off the listing
	// instead of probing for it
	const pushed = push_layers(stack, dir_abs, dir_rel, in_repo, presence, warnings);
	// outside a git repo a target-root `.prettierignore` is silently skipped (tsv
	// reads `.formatignore` there) - warn (decision + text from Rust, single source
	// of truth with the native CLI), pointing at the rename / `git init` fixes. The
	// preload raises it for no ancestor, which is why probe_ignore_presence can leave
	// `prettierignore` unasked outside a repo where this reads it.
	if (is_target_root) {
		const warning = stack.prettierignore_outside_repo_warning(
			dir_abs,
			in_repo,
			presence.prettierignore,
			presence.formatignore
		);
		if (warning !== undefined) warnings.push(warning);
	}
	// this dir's own `.gitignore`, if push_layers pushed one, turns the heuristic off for
	// its children - an unreadable or symlinked one pushes nothing, so the heuristic stays
	// on for the subtree and the warning it raised is what makes that visible
	const child_heuristic = heuristic_active && !pushed.gitignore;

	for (const entry of entries) {
		// PathBuf::push parity: insert the platform separator, and only when the
		// dir doesn't already end with one - so a trailing-slash root (`tsv
		// format src/`) yields `src/a.ts`, not `src//a.ts`, on either platform.
		// The separator has to be `sep` rather than a hardcoded `/`: discovered
		// paths are what the CLI prints and hands to the formatter, and the
		// native CLI's `entry.path()` spells them natively, so a `/` here makes
		// the two CLIs disagree on Windows over the same tree.
		const path = ends_with_sep(dir) ? `${dir}${entry.name}` : `${dir}${sep}${entry.name}`;
		// `path` relative to the format root, for matching ('' = the format root)
		const child_rel = dir_rel === '' ? entry.name : `${dir_rel}/${entry.name}`;
		if (entry.isDirectory()) {
			// the per-directory prune/descend decision (safety nets, the
			// build-output heuristic and its shadow warning, and the matcher)
			// lives in `tsv_discover`, shared with the native CLI via the verdict.
			// The FS walk + layer push/pop stay here.
			const verdict = stack.classify_dir(child_rel, child_heuristic);
			if (verdict !== 'descend') {
				// on `prune_warn` fetch the message from Rust (single source of
				// truth - the JS CLI never templates it). One warning per pruned dir.
				if (verdict === 'prune_warn') {
					const warning = stack.shadow_warning(child_rel, loose_root_of(format_root));
					if (warning !== undefined) warnings.push(warning);
				}
				continue;
			}
			// the child reads its own ignore files when we recurse into it
			collect_recursive(
				path,
				join(dir_abs, entry.name),
				child_rel,
				false,
				format_root,
				stack,
				child_heuristic,
				files,
				errors,
				warnings
			);
		} else if (entry.isFile() && stack.should_format_file(child_rel)) {
			files.push(path);
		}
	}

	pop_layers(stack, pushed);
}
