/**
 * `npm run perf:ab -- <base-ref> [<cand-ref>]` — a parse / format performance A/B between two
 * trees, per language, plus the type strip's, that exits non-zero on a regression.
 *
 * ## What it measures
 *
 * Each side is built from a frozen snapshot of its tree (`git archive` of the build inputs —
 * the workspace manifests, the toolchain pin, `.cargo/`, `src/` and `crates/`; never `tests/`
 * or the docs — into `~/.cache/tsv/perf_ab/<inputs-key>/`, its own `CARGO_TARGET_DIR`, `--release
 * --locked`, at `nice` / `ionice` idle priority), and the measuring drivers are the same on both
 * sides: the current checkout's `crates/tsv_debug/examples/perf_ab.rs` (every language's parse
 * and format) and `perf_ab_strip.rs` (the type strip) are copied over each snapshot before it
 * builds, so only the measured libraries differ (the first file's module doc says why they are
 * examples, the second's why the strip has its own).
 *
 * The drivers keep their entry-point calls in an `api` module (`perf_ab.rs`'s module doc):
 * every language parses into warm stores a handle of its own crate (`tsv_ts`, `tsv_svelte` and
 * `tsv_css` each have a `__private::WarmStores`) takes before each timed region and parks after
 * it, as the CLI's `Formatter` keeps them in a slot it owns (`parse_folded_into`, then
 * `format_folded_in` through `parsed_ref`); the strip driver parses with
 * `parse_or_fallback_into` and strips with `strip_into`, into TypeScript's warm
 * stores. Each side's tree is probed for the generation of entry points the drivers call
 * (`DRIVER_APIS`), and a tree older than the parse stores (before 0.9.0) is refused before it
 * builds. When a change moves an entry point, the old calls become an arm under a
 * `perf_ab_api` cfg passed to the example's own compilation (`build_args`: `cargo rustc … --
 * --cfg`, so every library builds as `cargo build` builds it), and the report names each
 * side's generation.
 *
 * One `DocArena` and the warm stores are reused across files and iterations, reset or parked
 * outside the timed regions. The candidate
 * defaults to the WORKING TREE — `HEAD` plus every uncommitted change, untracked non-ignored
 * files included — snapshotted through a throwaway
 * copy of the index (`git add -A` + `git write-tree` under `GIT_INDEX_FILE`; the copy takes the
 * index's mtime, floored to the second, so git's racy-clean check still rehashes a same-size
 * edit), so neither the
 * real index nor any ref moves (the snapshot's blobs land in the object store as unreachable
 * loose objects, which `git gc` prunes); naming a second ref measures that ref instead. A
 * snapshot is keyed by its BUILD INPUTS — the sha256 of `git ls-tree -r -z <tree> --
 * <BUILD_INPUTS>`, the same list the archive takes, minus the overlaid drivers — so a change to
 * `tests/`, the docs, `scripts/` or a driver file reuses the built snapshot. A built driver
 * is keyed by the driver's content hash and by its build RECIPE (`build_args` for the side's
 * generation, the `BUILD_FIXED_ENV` variables and the `BUILD_ENV` names, hashed), so a re-run reuses both and a recipe change rebuilds both sides
 * rather than measuring an old-recipe binary against a new one. A run keeps the
 * `KEEP_TREES` most recently used snapshots and evicts the rest. The report prints each side's
 * binary sha256, so two readings of one build can be told apart from two builds.
 *
 * The builds run in a cleared environment, gro's base set plus `BUILD_ENV`: a caller's
 * `RUSTFLAGS`, `CARGO_PROFILE_*`, `RUSTUP_TOOLCHAIN` or `RUSTC_WRAPPER` would otherwise reach one
 * side's build and not the other's — a cached base built under flags the candidate never saw.
 * Clearing rather than hashing them into the cache key, because the gate measures the shipped
 * release profile and nothing else; a flag experiment is a manual `profile` A/B. The drivers and
 * `perf` run in a cleared environment too, gro's base set and nothing else (`DRIVER_PASS_ENV`:
 * the drivers read only their arguments), the same for both sides, so a delta holds while the
 * absolute numbers can sit a little off a run under a whole shell environment (its size moves
 * the process's initial stack). Each built driver runs through a program handle made beneath
 * the cache's directory handle once its binary is in place (`PerfAbCache.driver`), and `perf`
 * is given that handle's path.
 *
 * Over the `../corpora` snapshot's collections, `--rounds` rounds (even, so each side goes
 * first in half of them) interleave the two sides language by language; in each, every side
 * runs the driver three times under `perf stat -e instructions:u`: the full pipeline (whose
 * per-file medians of `--iterations` iterations, summed per language, are the wall numbers —
 * `tsv_debug profile`'s statistic), parse only, and zero iterations (the process's fixed cost:
 * start-up, the corpus walk, the reads). Parse instructions are parse-only minus
 * zero-iteration, format instructions full minus parse-only, both per iteration; the strip's
 * full run parses twice, so its instructions are full minus twice parse-only plus the fixed
 * cost (`phase_instructions`). The wall delta
 * is paired per round; while a row's verdict is within its standard error of flipping and the
 * cap could settle it, the run adds balanced pairs of rounds up to `MAX_ROUNDS`
 * (`perf_ab_verdict.ts`, which holds the rule).
 *
 * ## The rule
 *
 * A row FAILS when its paired wall delta exceeds `WALL_REGRESSION_PCT` — unless its
 * instructions moved by less than `INSTRUCTIONS_LAYOUT_PCT` either way, which reads the wall
 * move as code layout and passes the row as LAYOUT — or when its instructions rose by more
 * than `INSTRUCTIONS_REGRESSION_PCT`, whatever the wall. A rise between the two instruction
 * thresholds under a passing wall is a WARN. Wall-clock sits on run-to-run noise and on
 * layout, so it needs the instruction escape; the instruction count is deterministic (it
 * repeats from run to run where the wall wanders), so a large rise is added work even when the
 * wall happened to stay under its line, and more rounds would not change it — only a row whose
 * verdict the wall line still decides earns the extra rounds.
 *
 * A wall FAIL whose instructions sit inside the WARN band, its wall within a layout move of
 * them, still exits 1 but is marked SIGN-OFF: the instruction rise is the change's real cost,
 * which a person accepts or fixes. A re-run cannot clear it — the wall drifts between sittings
 * by more than the in-run spread, so a pass there would be a re-rolled wall, not a cheaper
 * change. The run also prints its LAYOUT READING: the widest wall move among the
 * flat-instruction rows, what code placement alone gave this pair of builds.
 *
 * ## Collections
 *
 * Each full run's driver also prints its sums per collection, a directory directly under the
 * corpus, so the rows split with no extra timed run. A collection that slowed where the rest of
 * its language did not is picked from the walls, then counted by itself: one uninterleaved full,
 * parse-only and zero-iteration run per side over its directory (`count_picked`), which
 * confirms it or not. The report prints the picked ones, `--json` every collection's row. It WARNS
 * only: no verdict, exit code or round depends on it, and a count that fails is left out
 * (`perf_ab_collections.ts` holds the rule).
 *
 * ## Exit codes
 *
 * 0 every row passes; 1 a row regressed; 2 a harness error (bad arguments, a missing corpus, a
 * build or driver failure, a file set that differs between the sides or between runs, a
 * language with files on one side only, a warm driver that prints no valid `collections`, a
 * collection one run measured and another did not, nothing to measure, a non-finite statistic). When
 * `perf` is missing or denied the run says so loudly and grades wall-clock alone — no layout
 * escape, so any wall move over the threshold fails, and no instruction gate — rather than
 * refusing: a strict wall verdict is still a verdict.
 *
 * ## Counts alone
 *
 * `--counts` runs one round of one iteration (`COUNTS_ITERATIONS`) and grades the instruction column
 * alone, by its two thresholds: no wall, so no quiet machine, no load reading, no extra rounds
 * and no collections. It is the check to run while working; what it can't see (cache and branch
 * misses, layout) is the full run's. It needs `perf`, and exits 2 without it.
 *
 * ## One-shot rows
 *
 * `--one-shot` also times the public free functions a library caller reaches, each a whole call
 * with its output dropped inside the timer — on the thread's parked stores and doc arena, parked
 * back capped: `tsv_<lang>::parse_to_json` and
 * `tsv_<lang>::format`, and `tsv_ts::parse_imports` and `tsv_ts::strip` (their `*_with`
 * forms, the goal named, where the extension names the goal), through a third driver,
 * `crates/tsv_debug/examples/perf_ab_one_shot.rs`, built only with the flag: linked into a warm
 * driver, those calls would move the code the warm path runs (that file's module doc). Each
 * round runs it beside the warm runs, a full run, a parse-only one and a zero-iteration one per
 * side (`ONE_SHOT_PHASES`, `phase_instructions`). The rows are INFORMATIONAL: printed in a table of their own with each verdict in parentheses and
 * under the JSON's `one_shot*` keys, they never reach the exit code, the sign-off rows, the
 * layout reading, the extra rounds or the noisy and unsettled lists, and `rows` is the same with
 * or without the flag. TypeScript's `parse_to_json` parses a module and never retries as a
 * script, so a file only a script parses counts as an error there, on both sides alike.
 *
 * Linux only (`perf`, `ionice`). Not in `check`: it builds two release trees.
 *
 * @module
 */

import { resolve } from 'node:path';

import type { FsDir, FsReadDir } from '@fuzdev/gro/fs.ts';
import { is_fs_error } from '@fuzdev/gro/fs_error.ts';
import type { FsPaths } from '@fuzdev/gro/fs_paths.ts';
import type { SpawnProgram } from '@fuzdev/gro/spawn.ts';

import { CORPORA_COLLECTIONS } from '../benches/js/lib/corpora.ts';
import { lines_of } from '../benches/js/lib/text_lines.ts';
import {
	BUILD_ENV,
	exit_code_of,
	extract_tree,
	type ExtractTreeDeps,
	format_ending,
	git_out,
	HarnessError,
	list_tree,
	sha256_hex
} from './git_snapshot.ts';
import {
	COLLECTION_EXCESS_ERRORS,
	COLLECTION_EXCESS_PCT,
	COLLECTION_FLOOR_US,
	COLLECTION_UNEXPLAINED_PCT,
	collection_lines,
	collection_rows,
	type CollectionRow,
	type CollectionRun,
	type CollectionWalls,
	LOOSE_FILES,
	type PairedInstructions,
	read_collections,
	with_instructions
} from './perf_ab_collections.ts';
import {
	ab_row,
	type AbRow,
	build_inputs_of,
	build_recipe_text,
	CACHE_DIR_PATTERN,
	type CachedTree,
	DEFAULT_ROUNDS,
	type DriverPath,
	count_row,
	type CountRow,
	file_set_mismatch,
	type FileSet,
	format_pct,
	INSTRUCTIONS_LAYOUT_PCT,
	INSTRUCTIONS_REGRESSION_PCT,
	lang_presence,
	type Lang,
	LANG_PHASES,
	LANGS,
	layout_reading,
	MAX_ROUNDS,
	noisy_rows,
	NOISY_SPREAD_PCT,
	ONE_SHOT_PHASES,
	overall_passes,
	parse_perf_stat_counter,
	parse_perf_stat_instructions,
	phase_instructions,
	type Phase,
	render_count_table,
	render_table,
	row_is_ambiguous,
	row_is_settleable,
	type RowSamples,
	SIGN_OFF_EXCESS_PCT,
	sign_off_rows,
	trees_to_evict,
	unsettled_rows,
	WALL_REGRESSION_PCT,
	wall_delta_error,
	wants_more_rounds
} from './perf_ab_verdict.ts';

/** The measuring drivers, each an example overlaid on every snapshot before it builds: `format`
 * measures every language's parse + format, `strip` the type strip (its own example, so a tree
 * older than the strip still builds the format driver — `perf_ab_strip.rs`'s module doc), and
 * `one_shot` the public free functions behind `--one-shot` (its own example, so the warm drivers'
 * binaries are the same with or without the flag — `perf_ab_one_shot.rs`'s module doc). */
const DRIVERS = {
	format: { path: 'crates/tsv_debug/examples/perf_ab.rs', example: 'perf_ab' },
	strip: { path: 'crates/tsv_debug/examples/perf_ab_strip.rs', example: 'perf_ab_strip' },
	one_shot: { path: 'crates/tsv_debug/examples/perf_ab_one_shot.rs', example: 'perf_ab_one_shot' }
} as const;
type DriverKind = keyof typeof DRIVERS;
const DRIVER_KINDS: ReadonlyArray<DriverKind> = ['format', 'strip', 'one_shot'];
/** Every driver path, the one-shot driver's included: each is overlaid, never part of a key. */
const DRIVER_PATHS = DRIVER_KINDS.map((kind) => DRIVERS[kind].path);

function driver_of(lang: Lang, path: DriverPath): DriverKind {
	if (path === 'one_shot') return 'one_shot';
	return lang === 'strip' ? 'strip' : 'format';
}

/** The pattern (`git grep -E`) whose match in a crate's `Cargo.toml` says the crate depends on
 * `bumpalo`: a tsv_svelte manifest where it matches no line has a parse that takes no `Bump`,
 * since no item of the crate can name the type, and every tree older than the parse stores
 * depends on it. The manifest rather than a line of the
 * parse, whose declaration spans lines and whose body any edit may respell: the compiler holds
 * the dependency's absence to its meaning. Anchored at the line start, where a dependency is
 * declared, so a comment cannot answer for it. */
const DEPENDS_ON_BUMPALO = '^bumpalo([.]|[[:space:]]*=)';

/** The pattern (`git grep -E`) whose match in a tree's `crates/tsv_ts/src` says its parse takes a
 * reading, the goal and the dialect together: the declaration the strip driver calls, anchored at
 * the line start so a comment or a doc line naming it cannot answer for it. */
const TS_PARSE_TAKES_READING = '^pub fn parse_or_fallback_into[<(]';

/** One entry-point generation the drivers have an arm for: the `perf_ab_api` cfg value that
 * selects its arm (`null` for the current tree's, the unmarked arm), the `git grep -E` pattern
 * whose match in `path` says a tree is of it — with `absent`, a `path` with lines none of which
 * it matches (`probe_matches`) — and what its arms call, for the report. */
export interface DriverApi {
	cfg: string | null;
	probe: { pattern: string; path: string; absent?: true };
	calls: string;
}

/** The generations the drivers' `api` arms cover, newest first; a side takes the first whose
 * probe its tree matches (`tree_driver_api`), and a tree none matches — one older than the
 * parse stores — is refused, each probe anchored at the line start. The first is the current
 * tree's and must stay
 * so: when a change moves an entry point a driver calls, its arm takes a new `perf_ab_api`
 * value, gets an entry here below a new first entry whose probe tells the two apart, and the
 * workspace's `check-cfg` list names the value (`perf_ab.rs`'s module doc). */
export const DRIVER_APIS: ReadonlyArray<DriverApi> = [
	{
		cfg: null,
		probe: { pattern: TS_PARSE_TAKES_READING, path: 'crates/tsv_ts/src' },
		calls:
			'warm stores: every language parses into stores a WarmStores handle of its own crate parks between iterations; the TypeScript parse takes a reading, its goal and dialect'
	},
	{
		cfg: 'goal_option',
		probe: { pattern: DEPENDS_ON_BUMPALO, path: 'crates/tsv_svelte/Cargo.toml', absent: true },
		calls: 'warm stores: the same calls, the TypeScript parse taking an optional goal alone'
	}
];

const DEFAULT_ITERATIONS = 10;

/** `--counts`' default: a count repeats from run to run, so more iterations move a delta by
 * hundredths of a point at most. */
const COUNTS_ITERATIONS = 1;

/** What the one-shot rows are, printed above their table and kept in the JSON beside them. */
const ONE_SHOT_NOTE =
	'the public free functions, one whole call each (parse_to_json + format; parse_imports + ' +
	'strip), INFORMATIONAL: verdicts in parentheses, never graded. TypeScript parse_to_json parses ' +
	'a module only, so a script-goal file counts as an error on both sides';

/** The top-level tree entries a driver build reads — what a snapshot extracts AND what its
 * cache key hashes (`build_inputs`), one list for both. `Cargo.toml`, `crates` and `src` (the
 * root package's library) are required; the rest are taken when the tree has them. */
const BUILD_INPUTS = [
	'.cargo',
	'Cargo.lock',
	'Cargo.toml',
	'clippy.toml',
	'crates',
	'rust-toolchain.toml',
	'src'
];
const REQUIRED_BUILD_INPUTS = ['Cargo.toml', 'crates', 'src'];

/** The variables a driver build sets itself, the same for every snapshot. `CARGO_TARGET_DIR` is
 * relative to the build's working directory (the snapshot's `src/`), so each snapshot builds into
 * its own `target/` beside it. Part of the build RECIPE (`build_recipe_text`). */
export const BUILD_FIXED_ENV: Readonly<Record<string, string>> = { CARGO_TARGET_DIR: '../target' };

/** The program a driver build starts, which runs cargo at idle priority (`build_args`). */
export const BUILD_PROGRAM = 'nice';

/** A driver build's arguments to `BUILD_PROGRAM` for a side of the generation `api`, run in the
 * snapshot. With `BUILD_PROGRAM`, `BUILD_FIXED_ENV` and `BUILD_ENV` it is the build RECIPE, whose
 * hash names the binary (`build_recipe_text`). `cargo rustc` rather than `cargo build` so the
 * arm's cfg reaches the example's own compilation alone: every library builds as `cargo build`
 * builds it, on either side, with or without one. */
export function build_args(example: string, api: DriverApi): Array<string> {
	const values = DRIVER_APIS.flatMap((known) => (known.cfg === null ? [] : [`"${known.cfg}"`]));
	// with no older generation there is no arm to select and no cfg to declare
	const arm =
		values.length === 0
			? []
			: [
					'--',
					// declared on every build, as the workspace's `check-cfg` declares it, since a tree
					// older than that declaration would warn about the older arms' `cfg` on its own build
					'--check-cfg',
					`cfg(perf_ab_api, values(${values.join(', ')}))`,
					...(api.cfg === null ? [] : ['--cfg', `perf_ab_api="${api.cfg}"`])
				];
	return [
		'-n',
		'19',
		'ionice',
		'-c',
		'3',
		'cargo',
		'rustc',
		'--release',
		'--locked',
		'-p',
		'tsv_debug',
		'--example',
		example,
		'--message-format=json-render-diagnostics',
		...arm
	];
}

/** The host variables a driver, and `perf` around it, is given beside gro's base environment:
 * none, as the drivers read only their arguments, and `perf` finds its own configuration
 * through `HOME`. The same for both sides, so the A/B delta holds. */
export const DRIVER_PASS_ENV: ReadonlyArray<string> = [];

/** A 1-minute load average above this before the run warns: something else holds a core. */
const LOAD_WARN = 1;
/** The run itself keeps one core busy, so the after-reading is allowed one more. */
const LOAD_WARN_AFTER = LOAD_WARN + 1;

/** Processes whose presence means a build or a corpus run competes for the machine. */
const HEAVY_PROCESSES = ['rustc', 'cargo', 'tsv_debug'];

interface Options {
	base_ref: string;
	cand_ref: string | null;
	rounds: number;
	iterations: number;
	corpus: string;
	/** The snapshot cache, or null for the default under `~/.cache/tsv/perf_ab`. */
	cache: string | null;
	json: boolean;
	/** Whether to count instructions alone, in one round, with no wall verdict. */
	counts: boolean;
	/** Whether to time the one-shot public functions too (informational rows). */
	one_shot: boolean;
}

const USAGE = `usage: npm run perf:ab -- <base-ref> [<cand-ref>] [--rounds N] [--iterations N] [--corpus DIR] [--json]
  <cand-ref> defaults to the working tree (HEAD + uncommitted changes)
  --rounds N      interleaved base/cand rounds, even (default ${DEFAULT_ROUNDS}; an ambiguous row
                  extends the run by pairs up to ${MAX_ROUNDS})
  --iterations N  iterations per file per run (default ${DEFAULT_ITERATIONS})
  --corpus DIR    corpus directory (default ${CORPORA_COLLECTIONS})
  --one-shot      also time the public one-shot functions (a whole call each): informational
                  rows in a table of their own, never graded
  --counts        instructions alone: one round, --iterations ${COUNTS_ITERATIONS} by default, no wall verdict, so it
                  needs \`perf\` but no quiet machine; takes no --rounds
  --json          print the result as JSON instead of the table, every collection's rows included`;

/** The options `args` give, `'help'` for `--help`; relative paths resolve against `checkout`. */
function parse_options(args: ReadonlyArray<string>, checkout: string): Options | 'help' {
	const positional: Array<string> = [];
	let rounds: number | null = null;
	let iterations: number | null = null;
	let corpus = CORPORA_COLLECTIONS;
	let cache: string | null = null;
	let json = false;
	let one_shot = false;
	let counts = false;
	const count = (flag: string, value: string | undefined): number => {
		const n = Number(value);
		if (!Number.isInteger(n) || n < 1) throw new HarnessError(`${flag} takes a positive integer`);
		return n;
	};
	for (let i = 0; i < args.length; i++) {
		const arg = args[i]!;
		if (arg === '--rounds') rounds = count(arg, args[++i]);
		else if (arg === '--iterations') iterations = count(arg, args[++i]);
		else if (arg === '--corpus') {
			const value = args[++i];
			if (!value) throw new HarnessError('--corpus takes a directory');
			corpus = value;
		} else if (arg === '--cache') {
			// internal, for `branch:report`, which keeps its runs beneath its own cache
			const value = args[++i];
			if (!value) throw new HarnessError('--cache takes a directory');
			cache = value;
		} else if (arg === '--json') json = true;
		else if (arg === '--one-shot') one_shot = true;
		else if (arg === '--counts') counts = true;
		else if (arg === '--help' || arg === '-h') return 'help';
		else if (arg.startsWith('-')) throw new HarnessError(`unknown flag ${arg}`);
		else positional.push(arg);
	}
	if (positional.length < 1 || positional.length > 2) {
		throw new HarnessError('expected <base-ref> and an optional <cand-ref>');
	}
	if (counts && rounds !== null) {
		throw new HarnessError('--counts runs one round: it takes no --rounds');
	}
	if (rounds !== null && rounds % 2 !== 0) {
		throw new HarnessError(
			`--rounds ${rounds}: takes an even count, so each side goes first equally often`
		);
	}
	return {
		base_ref: positional[0]!,
		cand_ref: positional[1] ?? null,
		rounds: counts ? 1 : (rounds ?? DEFAULT_ROUNDS),
		iterations: iterations ?? (counts ? COUNTS_ITERATIONS : DEFAULT_ITERATIONS),
		corpus: resolve(checkout, corpus),
		cache: cache === null ? null : resolve(checkout, cache),
		json,
		counts,
		one_shot
	};
}

/** One measured side: what it is called, the tree it builds, and that tree's build inputs. */
export interface Side {
	label: string;
	/** The commit, or null for a working-tree snapshot. */
	commit: string | null;
	tree: string;
	/** The snapshot's cache directory name: the sha256 of the build-inputs listing. */
	key: string;
	/** The `BUILD_INPUTS` entries the tree has — what its snapshot extracts. */
	inputs: Array<string>;
	/** The entry-point generation the drivers build against for this tree (`DRIVER_APIS`). */
	api: DriverApi;
}

/** The snapshot cache a run builds into, and how it runs what it built there. */
export interface PerfAbCache {
	/** The cache's directory: the snapshots, the built drivers, the scratch index and `perf
	 * stat`'s output. */
	dir: FsDir;
	/** The built driver at `name`, a path beneath `dir`, as a program, made once its binary is
	 * in place. */
	driver: (name: string) => SpawnProgram;
}

/** What `run_perf_ab_command` reaches: the checkout, the paths it is given, the cache, and each
 * program it runs, every one built by the root with the environment it gets. */
export interface PerfAbDeps extends ExtractTreeDeps {
	/** The checkout: the drivers' sources, the working directory of `git` and of the drivers, and
	 * what a relative `--corpus` or `--cache` resolves against. */
	checkout: FsReadDir;
	/** Opens a path from outside: the corpus, and the index a linked worktree keeps outside the
	 * checkout. */
	fs_paths: FsPaths;
	/** `HOME`, beneath which the default cache sits. */
	home: string | undefined;
	/** Opens the cache at `path`, absolute, made when missing. */
	open_cache: (path: string) => Promise<PerfAbCache>;
	/** `git` with `GIT_INDEX_FILE` set to `index`, for the working-tree snapshot. */
	git_with_index: (index: string) => SpawnProgram;
	/** `BUILD_PROGRAM`, in the build environment (`BUILD_ENV`, `BUILD_FIXED_ENV`). */
	build: SpawnProgram;
	/** `perf`, or `null` when it is not installed. */
	perf: SpawnProgram | null;
	/** `pgrep`, or `null` when it is not installed. */
	pgrep: SpawnProgram | null;
	/** The 1-minute load average. */
	load_1m: () => number;
}

/** The cache key and the present build inputs of `tree`, from one recursive `git ls-tree`
 * listing of `BUILD_INPUTS` (the drivers left out: the overlay replaces them), and the
 * generation of entry points the drivers build against. */
async function build_inputs(
	deps: PerfAbDeps,
	tree: string
): Promise<{ key: string; inputs: Array<string>; api: DriverApi }> {
	const listing = await list_tree(deps.git, deps.checkout, tree, BUILD_INPUTS);
	const { names, missing, key_text } = build_inputs_of(
		listing,
		REQUIRED_BUILD_INPUTS,
		DRIVER_PATHS
	);
	if (missing.length > 0) {
		throw new HarnessError(`tree ${tree} has no ${missing.join(', ')} — not a tsv workspace`);
	}
	return {
		key: await sha256_hex(new TextEncoder().encode(key_text)),
		inputs: names,
		api: await tree_driver_api(deps.git, deps.checkout, tree)
	};
}

/** The first of `DRIVER_APIS` whose probe `tree` matches, run in `cwd`; a tree none matches
 * is refused, before either side builds. */
export async function tree_driver_api(
	git: SpawnProgram,
	cwd: FsReadDir,
	tree: string
): Promise<DriverApi> {
	for (const api of DRIVER_APIS) {
		if (await probe_matches(git, cwd, tree, api.probe)) return api;
	}
	throw new HarnessError(
		`tree ${tree} is of no generation the drivers have an arm for: perf:ab measures trees ` +
			'with the parse stores (0.9.0 and later), whose tsv_svelte no longer depends on bumpalo'
	);
}

/** Whether `tree` is of a probe's generation, run in `cwd`: `pattern` matches a line under
 * `path`, or, for an `absent` probe, `path` has lines and none of them matches — so a tree
 * without the file is never read as the generation its absence would name. */
async function probe_matches(
	git: SpawnProgram,
	cwd: FsReadDir,
	tree: string,
	{ pattern, path, absent }: DriverApi['probe']
): Promise<boolean> {
	if (absent !== true) return await tree_matches(git, cwd, tree, pattern, path);
	return (
		(await tree_matches(git, cwd, tree, '^', path)) &&
		!(await tree_matches(git, cwd, tree, pattern, path))
	);
}

/** Whether `pattern` (`git grep -E`) matches a line under `path` in `tree`, run in `cwd`
 * (exit 1 is "no", anything but 0 or 1 an error). */
async function tree_matches(
	git: SpawnProgram,
	cwd: FsReadDir,
	tree: string,
	pattern: string,
	path: string
): Promise<boolean> {
	const args = ['grep', '-q', '-E', pattern, tree, '--', path];
	const result = await git.out(args, { cwd });
	const code = exit_code_of(result);
	if (code === 0) return true;
	if (code === 1) return false;
	throw new HarnessError(`git ${args.join(' ')} failed:\n${result.stderr.trim()}`);
}

async function resolve_ref(deps: PerfAbDeps, ref: string): Promise<Side> {
	const git = (args: ReadonlyArray<string>) => git_out(deps.git, deps.checkout, args);
	const commit = await git(['rev-parse', '--verify', '--quiet', `${ref}^{commit}`]).catch(() => {
		throw new HarnessError(`not a commit: ${ref}`);
	});
	const tree = await git(['rev-parse', `${commit}^{tree}`]);
	return {
		label: `${ref} (${commit.slice(0, 9)})`,
		commit,
		tree,
		...(await build_inputs(deps, tree))
	};
}

/** Snapshot the working tree as a git tree object through a throwaway copy of the index. */
async function resolve_worktree(deps: PerfAbDeps, cache: FsDir): Promise<Side> {
	const git = (args: ReadonlyArray<string>) => git_out(deps.git, deps.checkout, args);
	const index = resolve(deps.checkout.path, await git(['rev-parse', '--git-path', 'index']));
	const opened = await deps.fs_paths.open_path(index);
	const scratch = `index.${deps.pid}`;
	// Git rehashes an entry whose stat matches only when it is RACILY clean — its recorded mtime
	// not older than the index file's own — so a same-size edit in the second the index was
	// written passes as clean against a copy timestamped now. The copy takes the index's mtime,
	// floored to the second (stat before read: an index rewritten between them is copied under
	// the older mtime), which can only widen the set git rehashes, never narrow it.
	const info = await opened.dir.stat(opened.path);
	if (info === null) throw new HarnessError(`no git index at ${index}`);
	await cache.write(scratch, await opened.dir.read(opened.path));
	await cache.set_times(scratch, { mtime_ms: Math.floor(info.mtime_ms / 1000) * 1000 });
	try {
		const scratch_git = deps.git_with_index(`${cache.path}/${scratch}`);
		await git_out(scratch_git, deps.checkout, ['add', '-A']);
		const tree = await git_out(scratch_git, deps.checkout, ['write-tree']);
		const head = await git(['rev-parse', 'HEAD']);
		const head_tree = await git(['rev-parse', 'HEAD^{tree}']);
		const label =
			tree === head_tree
				? `worktree (= HEAD ${head.slice(0, 9)})`
				: `worktree (HEAD ${head.slice(0, 9)} + changes)`;
		return { label, commit: null, tree, ...(await build_inputs(deps, tree)) };
	} finally {
		await cache.remove(scratch, { missing_ok: true });
	}
}

/** Keep the snapshots this run measures plus the most recently used others (`KEEP_TREES` in
 * all); delete the rest, and mark the measured ones used now. */
async function evict_cache(cache: FsDir, sides: ReadonlyArray<Side>): Promise<void> {
	const in_use = new Set(sides.map((side) => side.key));
	const now = Date.now();
	for (const tree of in_use) {
		if (await cache.exists(tree)) await cache.set_times(tree, { mtime_ms: now });
	}
	const trees: Array<CachedTree> = [];
	for await (const entry of cache.list()) {
		if (entry.kind !== 'directory' || !CACHE_DIR_PATTERN.test(entry.name)) continue;
		const info = await cache.stat(entry.name);
		if (info !== null) trees.push({ name: entry.name, mtime_ms: info.mtime_ms });
	}
	for (const name of trees_to_evict(trees, in_use)) {
		console.error(`perf:ab: evicting cached snapshot ${name.slice(0, 12)}`);
		await cache.remove(name, { recursive: true, missing_ok: true });
	}
}

/** One driver as the run builds it: its source and the source's hash. */
export interface DriverBuild {
	kind: DriverKind;
	source: Uint8Array;
	hash: string;
}

/** The hash of `example`'s build RECIPE for a side of the generation `api`
 * (`build_recipe_text`). */
export async function driver_recipe_hash(example: string, api: DriverApi): Promise<string> {
	return await sha256_hex(
		new TextEncoder().encode(
			build_recipe_text([BUILD_PROGRAM, ...build_args(example, api)], BUILD_FIXED_ENV, BUILD_ENV)
		)
	);
}

/** The name, beneath the cache, of `driver`'s binary for a side: content-addressed by the
 * side's build inputs, the driver's source and the build recipe for the side's generation
 * (`driver_recipe_hash`), so a binary of that name is never rebuilt. */
export function driver_binary_name(
	side_key: string,
	driver: DriverBuild,
	recipe_hash: string
): string {
	const { example } = DRIVERS[driver.kind];
	return `${side_key}/${example}-${driver.hash.slice(0, 16)}-${recipe_hash.slice(0, 16)}`;
}

/** `path`, absolute, as a path beneath `dir`. */
export function path_beneath(dir: FsReadDir, path: string): string {
	const prefix = `${dir.path}/`;
	if (!path.startsWith(prefix)) throw new HarnessError(`${path} is not beneath ${dir.path}`);
	return path.slice(prefix.length);
}

/** What `ensure_driver` runs: the snapshot's extraction and the build. */
export interface EnsureDriverDeps extends ExtractTreeDeps {
	/** `BUILD_PROGRAM`, in the build environment. */
	build: SpawnProgram;
}

/** Build (or reuse) `driver` for `side`; returns the binary's path beneath `cache`. */
export async function ensure_driver(
	deps: EnsureDriverDeps,
	cache: FsDir,
	side: Side,
	driver: DriverBuild
): Promise<string> {
	const { path: driver_path, example } = DRIVERS[driver.kind];
	const binary = driver_binary_name(side.key, driver, await driver_recipe_hash(example, side.api));
	if (await cache.exists(binary)) {
		console.error(`perf:ab: ${side.label}: reusing ${cache.path}/${binary}`);
		return binary;
	}
	await cache.mkdir(side.key, { recursive: true });
	const base = cache.dir(side.key);
	if (!(await base.exists('src'))) {
		console.error(
			`perf:ab: ${side.label}: snapshotting tree ${side.tree.slice(0, 12)} (build inputs ${side.key.slice(0, 12)})`
		);
		await extract_tree(deps, side.tree, side.inputs, base, 'src');
	}
	const src = base.dir('src');
	const overlay_dir = driver_path.slice(0, driver_path.lastIndexOf('/'));
	await src.mkdir(overlay_dir, { recursive: true });
	await src.write(driver_path, driver.source);

	console.error(
		`perf:ab: ${side.label}: building the ${example} driver (release, idle priority; ${driver.kind === 'one_shot' ? 'one-shot: the public free functions, the same calls on every generation' : side.api.calls})`
	);
	const child = await deps.build.start(build_args(example, side.api), {
		cwd: src,
		stdio: ['ignore', 'pipe', 'inherit']
	});
	let executable: string | null = null;
	for await (const line of lines_of(child.stdout!)) {
		let message: unknown;
		try {
			message = JSON.parse(line);
		} catch {
			continue;
		}
		const {
			reason,
			target,
			executable: path
		} = message as {
			reason?: unknown;
			target?: { kind?: unknown; name?: unknown };
			executable?: unknown;
		};
		if (
			reason === 'compiler-artifact' &&
			target?.name === example &&
			Array.isArray(target.kind) &&
			target.kind.includes('example') &&
			typeof path === 'string'
		) {
			executable = path;
		}
	}
	const status = await child.closed;
	const code = exit_code_of(status);
	if (code === null) {
		// a signal or a stop ends cargo before it can say why, so neither cause below applies
		throw new HarnessError(
			`building the ${example} driver for ${side.label} failed (cargo ${format_ending(status)}).`
		);
	}
	if (code !== 0) {
		// cargo's stderr is inherited, so its own diagnosis is already on the terminal
		throw new HarnessError(
			`building the ${example} driver for ${side.label} failed (cargo ${format_ending(status)}); ` +
				`cargo's output above says why. One possible cause: the driver compiles against each ` +
				`tree's language-crate entry points, so a tree older than those entry points can't build it.`
		);
	}
	if (executable === null) {
		throw new HarnessError(
			`building the ${example} driver for ${side.label} failed (no executable reported): cargo ` +
				`exited 0 without naming the ${example} example's executable in its JSON messages.`
		);
	}
	// Copied out of the target dir so a later build for another driver hash cannot replace it,
	// under a temporary name renamed into place so an interrupted copy is never reused.
	const partial = `${binary}.partial.${deps.pid}`;
	await cache.copy(path_beneath(cache, executable), partial);
	await cache.set_mode(partial, 0o755);
	await cache.rename(partial, binary);
	return binary;
}

/** A built driver: its binary's path beneath the cache, and the program that runs it. */
export interface BuiltDriver {
	name: string;
	program: SpawnProgram;
}

/** One side's built drivers; `one_shot` is null when the run has no `--one-shot`. */
export interface Binaries {
	format: BuiltDriver;
	strip: BuiltDriver;
	one_shot: BuiltDriver | null;
}

/** The drivers a run builds, read from the checkout: the one-shot driver only with `--one-shot`. */
export type DriverBuilds = Readonly<Record<'format' | 'strip', DriverBuild>> & {
	readonly one_shot: DriverBuild | null;
};

/** Build (or reuse) `side`'s drivers, the one-shot driver only when `drivers` holds it, each made
 * a program through the cache once its binary is in place. */
export async function build_side(
	deps: EnsureDriverDeps,
	cache: PerfAbCache,
	side: Side,
	drivers: DriverBuilds
): Promise<Binaries> {
	const built = async (driver: DriverBuild): Promise<BuiltDriver> => {
		const name = await ensure_driver(deps, cache.dir, side, driver);
		return { name, program: cache.driver(name) };
	};
	return {
		format: await built(drivers.format),
		strip: await built(drivers.strip),
		one_shot: drivers.one_shot === null ? null : await built(drivers.one_shot)
	};
}

/** Whether `perf stat -e instructions:u` works here; the reason when it does not. */
async function probe_perf(perf: SpawnProgram | null): Promise<string | null> {
	if (perf === null) return '`perf` is not installed';
	const result = await perf.out(['stat', '-x,', '-e', 'instructions:u', '--', 'true']);
	if (exit_code_of(result) !== 0) {
		return `perf stat ${format_ending(result)}: ${result.stderr.trim()}`;
	}
	if (parse_perf_stat_instructions(result.stderr) === null) {
		return `perf stat counted no instructions:u (${result.stderr.trim() || 'no output'})`;
	}
	return null;
}

interface DriverOutput extends FileSet {
	iterations: number;
	parse_us: number;
	/** The wall of the work after the parse — the format driver's `format_us`, the strip
	 * driver's `strip_us`. */
	work_us: number;
	/** The formatted (or stripped) output's bytes, summed over the files (zero under
	 * `--parse-only`). */
	output_bytes: number;
	/** Retired user instructions for the whole process, or null without `perf`. */
	instructions: number | null;
	/** User cycles for the whole process, or null when `perf` did not count them. */
	cycles: number | null;
	/** The sums split by collection; empty on the one-shot path, whose driver prints none. */
	collections: Array<CollectionRun>;
}

type DriverMode = 'full' | 'parse' | 'fixed';

/** What a driver run needs besides the driver: `perf`, where both run, and where `perf` writes. */
interface DriverRunner {
	checkout: FsReadDir;
	perf: SpawnProgram | null;
	cache: FsDir;
	pid: number;
	options: Options;
}

async function run_driver(
	runner: DriverRunner,
	driver: SpawnProgram,
	lang: Lang,
	mode: DriverMode,
	use_perf: boolean,
	path: DriverPath = 'warm'
): Promise<DriverOutput> {
	const { options, cache } = runner;
	const binary = driver.path;
	const iterations = mode === 'fixed' ? 0 : options.iterations;
	// the strip driver measures one language and takes no `--lang`; the one-shot driver takes all
	const driver_args =
		lang === 'strip' && path === 'warm'
			? [options.corpus, '--iterations', String(iterations)]
			: [options.corpus, '--lang', lang, '--iterations', String(iterations)];
	if (mode === 'parse') driver_args.push('--parse-only');
	const stat_file = `perf_stat.${runner.pid}.csv`;
	const result =
		use_perf && runner.perf !== null
			? await runner.perf.out(
					[
						'stat',
						'-x,',
						'-e',
						'instructions:u,cycles:u',
						'-o',
						`${cache.path}/${stat_file}`,
						'--',
						binary,
						...driver_args
					],
					{ cwd: runner.checkout }
				)
			: await driver.out(driver_args, { cwd: runner.checkout });
	if (exit_code_of(result) !== 0) {
		throw new HarnessError(
			`driver ${binary} ${driver_args.join(' ')} ${format_ending(result)}:\n${result.stderr.trim()}`
		);
	}
	let instructions: number | null = null;
	let cycles: number | null = null;
	if (use_perf) {
		const stat_text = await cache.read_text(stat_file);
		await cache.remove(stat_file, { missing_ok: true });
		instructions = parse_perf_stat_instructions(stat_text);
		if (instructions === null) throw new HarnessError(`perf stat counted nothing:\n${stat_text}`);
		cycles = parse_perf_stat_counter(stat_text, 'cycles');
	}
	let printed: Record<string, unknown>;
	try {
		printed = JSON.parse(result.stdout);
	} catch {
		throw new HarnessError(`driver ${binary} printed no JSON:\n${result.stdout}`);
	}
	const number_of = (field: string): number => {
		const value = printed[field];
		if (typeof value !== 'number') {
			throw new HarnessError(`driver ${binary} printed no number \`${field}\`:\n${result.stdout}`);
		}
		return value;
	};
	const work_field = lang === 'strip' ? 'strip_us' : 'format_us';
	let collections: Array<CollectionRun> = [];
	if (path === 'warm') {
		try {
			collections = read_collections(printed.collections, work_field);
		} catch (err) {
			throw new HarnessError(
				`driver ${binary} printed ${err instanceof Error ? err.message : err}:\n${result.stdout}`
			);
		}
	}
	return {
		files: number_of('files'),
		bytes: number_of('bytes'),
		errors: number_of('errors'),
		iterations: number_of('iterations'),
		parse_us: number_of('parse_us'),
		work_us: number_of(work_field),
		output_bytes: number_of('output_bytes'),
		instructions,
		cycles,
		collections
	};
}

/** The names among `HEAVY_PROCESSES` running right now (one `pgrep` each; empty when `pgrep`
 * itself is missing). */
async function heavy_processes(pgrep: SpawnProgram | null): Promise<Array<string>> {
	const running: Array<string> = [];
	if (pgrep === null) return running;
	for (const name of HEAVY_PROCESSES) {
		try {
			if (exit_code_of(await pgrep.out(['-x', name])) === 0) running.push(name);
		} catch {
			return running;
		}
	}
	return running;
}

/** Print a load reading plus the heavy processes running now, warning over `threshold`. */
async function report_load(
	pgrep: SpawnProgram | null,
	when: 'before' | 'after',
	load: number,
	threshold: number
): Promise<void> {
	const heavy = await heavy_processes(pgrep);
	console.error(
		`perf:ab: 1-minute load ${when}: ${load.toFixed(2)}` +
			(heavy.length > 0 ? ` (running: ${heavy.join(', ')})` : '')
	);
	if (load > threshold || heavy.length > 0) {
		console.error(
			`perf:ab: ⚠️  the machine is not quiet ${when} the run — wall-clock medians may be skewed`
		);
	}
}

function binary_for(binaries: Binaries, lang: Lang, path: DriverPath = 'warm'): SpawnProgram {
	const kind = driver_of(lang, path);
	const binary = binaries[kind];
	if (binary === null) throw new HarnessError(`${lang}: no ${kind} driver was built`);
	return binary.program;
}

interface SideSamples {
	parse: RowSamples;
	/** The second phase's samples: format, or the strip's walk + blank. */
	work: RowSamples;
	/** Cycles per iteration per round, fixed cost removed, for `parse` then the work (`phase_instructions`
	 * over the cycle counts); empty when a run counted no cycles. */
	parse_cycles: Array<number>;
	work_cycles: Array<number>;
	/** The first full run's file set; every later full run must match it. */
	file_set: FileSet | null;
	/** The first full run's formatted bytes; every later full run must match it. */
	output_bytes: number | null;
	/** Each full run's collections, one entry a round. */
	collections: Array<Array<CollectionRun>>;
}

function empty_samples(): SideSamples {
	return {
		parse: { wall_us: [], instructions: [] },
		work: { wall_us: [], instructions: [] },
		parse_cycles: [],
		work_cycles: [],
		file_set: null,
		output_bytes: null,
		collections: []
	};
}

/** Measure one round of `langs`, `first` side first: each side's warm runs, then, when
 * `one_shot_samples` is given, its one-shot runs. */
async function run_round(
	round: number,
	langs: ReadonlyArray<Lang>,
	binaries: ReadonlyArray<Binaries>,
	sides: ReadonlyArray<Side>,
	samples: ReadonlyArray<Record<Lang, SideSamples>>,
	one_shot_samples: ReadonlyArray<Record<Lang, SideSamples>> | null,
	runner: DriverRunner,
	use_perf: boolean
): Promise<void> {
	const order = round % 2 === 0 ? [0, 1] : [1, 0];
	for (const lang of langs) {
		console.error(`perf:ab: round ${round + 1} ${lang}`);
		for (const i of order) {
			const label = sides[i]!.label;
			await measure_side(
				runner,
				binary_for(binaries[i]!, lang),
				lang,
				label,
				samples[i]![lang],
				use_perf,
				'warm'
			);
			if (one_shot_samples !== null) {
				await measure_side(
					runner,
					binary_for(binaries[i]!, lang, 'one_shot'),
					lang,
					label,
					one_shot_samples[i]![lang],
					use_perf,
					'one_shot'
				);
			}
		}
	}
}

/**
 * Run one side's driver for `lang` on `path` and add the round's samples to `s`: the full run,
 * then under `perf` the parse-only run and the zero-iteration one (each driver's own: the
 * one-shot driver is another binary, so the warm driver's fixed cost is not its).
 */
async function measure_side(
	runner: DriverRunner,
	binary: SpawnProgram,
	lang: Lang,
	label: string,
	s: SideSamples,
	use_perf: boolean,
	path: DriverPath
): Promise<void> {
	const { options } = runner;
	const which = path === 'one_shot' ? `${lang} one-shot` : lang;
	const full = await run_driver(runner, binary, lang, 'full', use_perf, path);
	if (s.file_set === null) {
		s.file_set = { files: full.files, bytes: full.bytes, errors: full.errors };
		s.output_bytes = full.output_bytes;
	} else {
		const mismatch = file_set_mismatch(s.file_set, full);
		if (mismatch !== null) {
			throw new HarnessError(`${label} ${which}: one run measured ${mismatch} — the corpus moved`);
		}
		if (full.output_bytes !== s.output_bytes) {
			throw new HarnessError(
				`${label} ${which}: the output changed between runs ` +
					`(${s.output_bytes} bytes, then ${full.output_bytes}) — a nondeterministic ${lang === 'strip' ? 'strip' : 'format'}`
			);
		}
	}
	s.parse.wall_us.push(full.parse_us);
	s.work.wall_us.push(full.work_us);
	s.collections.push(full.collections);
	if (!use_perf) return;
	const parse = await run_driver(runner, binary, lang, 'parse', use_perf, path);
	const zero = await run_driver(runner, binary, lang, 'fixed', use_perf, path);
	const [parse_instructions, work_instructions] = phase_instructions(
		lang,
		{ full: full.instructions!, parse: parse.instructions!, fixed: zero.instructions! },
		options.iterations,
		path
	);
	s.parse.instructions.push(parse_instructions);
	s.work.instructions.push(work_instructions);
	if (full.cycles !== null && parse.cycles !== null && zero.cycles !== null) {
		const [parse_cycles, work_cycles] = phase_instructions(
			lang,
			{ full: full.cycles, parse: parse.cycles, fixed: zero.cycles },
			options.iterations,
			path
		);
		s.parse_cycles.push(parse_cycles);
		s.work_cycles.push(work_cycles);
	}
}

/** Each row's median cycles per iteration on each side, keyed `<lang> <phase>`, for the JSON
 * output only: the verdict reads wall and instructions, never cycles. */
function cycles_by_row(
	langs: ReadonlyArray<Lang>,
	samples: ReadonlyArray<Record<Lang, SideSamples>>,
	phases: Readonly<Record<Lang, readonly [Phase, Phase]>> = LANG_PHASES
): Record<string, { base: number; cand: number }> {
	const median = (xs: ReadonlyArray<number>): number => {
		const sorted = [...xs].sort((a, b) => a - b);
		const mid = Math.floor(sorted.length / 2);
		return sorted.length % 2 ? sorted[mid]! : (sorted[mid - 1]! + sorted[mid]!) / 2;
	};
	const out: Record<string, { base: number; cand: number }> = {};
	for (const lang of langs) {
		const [parse_phase, work_phase] = phases[lang];
		for (const [phase, key] of [
			[parse_phase, 'parse_cycles'],
			[work_phase, 'work_cycles']
		] as const) {
			const b = samples[0]![lang][key];
			const c = samples[1]![lang][key];
			if (b.length > 0 && c.length > 0)
				out[`${lang} ${phase}`] = { base: median(b), cand: median(c) };
		}
	}
	return out;
}

function grade(
	langs: ReadonlyArray<Lang>,
	samples: ReadonlyArray<Record<Lang, SideSamples>>,
	phases: Readonly<Record<Lang, readonly [Phase, Phase]>> = LANG_PHASES
): Array<AbRow> {
	const rows: Array<AbRow> = [];
	for (const lang of langs) {
		const [b, c] = [samples[0]![lang], samples[1]![lang]];
		const [parse_phase, work_phase] = phases[lang];
		for (const [phase, key] of [
			[parse_phase, 'parse'],
			[work_phase, 'work']
		] as const) {
			try {
				rows.push(ab_row(lang, phase, b[key], c[key]));
			} catch (err) {
				throw new HarnessError(`${lang} ${phase}: ${err instanceof Error ? err.message : err}`);
			}
		}
	}
	return rows;
}

/** Refuse a language whose sides measured different files, and name the files both left out. */
function check_file_sets(
	langs: ReadonlyArray<Lang>,
	samples: ReadonlyArray<Record<Lang, SideSamples>>,
	one_shot_samples: ReadonlyArray<Record<Lang, SideSamples>> | null
): void {
	for (const lang of langs) {
		const [b, c] = [samples[0]![lang].file_set!, samples[1]![lang].file_set!];
		const mismatch = file_set_mismatch(b, c);
		if (mismatch !== null) {
			throw new HarnessError(
				`${lang}: the sides measured different file sets (base, then cand: ${mismatch}) — ` +
					`a medians sum over different files is not an A/B`
			);
		}
		if (b.errors > 0) {
			console.error(
				`perf:ab: ⚠️  ${lang}: ${b.errors} files failed to parse on both sides (left out)`
			);
		}
		if (one_shot_samples !== null) {
			const [ob, oc] = [one_shot_samples[0]![lang].file_set!, one_shot_samples[1]![lang].file_set!];
			const one_shot_mismatch = file_set_mismatch(ob, oc);
			if (one_shot_mismatch !== null) {
				throw new HarnessError(
					`${lang} one-shot: the sides measured different file sets (base, then cand: ${one_shot_mismatch})`
				);
			}
			if (ob.errors > 0) {
				console.error(
					`perf:ab: ${lang} one-shot: ${ob.errors} files failed to parse on both sides (left out)` +
						(lang === 'ts'
							? ` — \`parse_to_json\` parses a module and never retries as a script`
							: '')
				);
			}
		}
	}
}

/** `grade` for a counts-only run, whose one round holds one count a side. */
function grade_counts(
	langs: ReadonlyArray<Lang>,
	samples: ReadonlyArray<Record<Lang, SideSamples>>,
	phases: Readonly<Record<Lang, readonly [Phase, Phase]>> = LANG_PHASES
): Array<CountRow> {
	return langs.flatMap((lang) => {
		const [b, c] = [samples[0]![lang], samples[1]![lang]];
		const [parse_phase, work_phase] = phases[lang];
		const row = (phase: Phase, base: RowSamples, cand: RowSamples): CountRow => {
			try {
				return count_row(lang, phase, base.instructions[0]!, cand.instructions[0]!);
			} catch (err) {
				throw new HarnessError(err instanceof Error ? err.message : String(err));
			}
		};
		return [row(parse_phase, b.parse, c.parse), row(work_phase, b.work, c.work)];
	});
}

/** Every row of `langs` split by collection, read from the walls alone. */
function read_collection_rows(
	langs: ReadonlyArray<Lang>,
	samples: ReadonlyArray<Record<Lang, SideSamples>>
): Array<CollectionRow> {
	const rows: Array<CollectionRow> = [];
	for (const lang of langs) {
		const [b, c] = [samples[0]![lang], samples[1]![lang]];
		const first = b.collections[0]!;
		for (const [i, phase] of LANG_PHASES[lang].entries()) {
			const [key, field] =
				i === 0 ? (['parse', 'parse_us'] as const) : (['work', 'work_us'] as const);
			const walls_of = (s: SideSamples, name: string): Array<number> =>
				s.collections.map((run) => {
					const found = run.find((collection) => collection.name === name);
					if (found === undefined) {
						throw new HarnessError(`${lang}: a run measured no ${name} files — the corpus moved`);
					}
					return found[field];
				});
			const collections = first.map(({ name, files, bytes }): CollectionWalls => ({
				name,
				files,
				bytes,
				base: walls_of(b, name),
				cand: walls_of(c, name)
			}));
			rows.push(
				...collection_rows(lang, phase, { base: b[key].wall_us, cand: c[key].wall_us }, collections)
			);
		}
	}
	return rows;
}

/** Count one collection's instructions for `lang` on both sides, its parse then its work: the
 * three runs a round counts, over the collection's directory. */
async function count_collection(
	runner: DriverRunner,
	binaries: ReadonlyArray<Binaries>,
	lang: Lang,
	name: string
): Promise<[PairedInstructions, PairedInstructions]> {
	const { options } = runner;
	const over: DriverRunner = {
		...runner,
		options: { ...options, corpus: `${options.corpus}/${name}` }
	};
	const counts: Array<[number, number]> = [];
	for (const side of binaries) {
		const count = async (mode: DriverMode): Promise<number> =>
			(await run_driver(over, binary_for(side, lang), lang, mode, true)).instructions!;
		const totals = {
			full: await count('full'),
			parse: await count('parse'),
			fixed: await count('fixed')
		};
		counts.push(phase_instructions(lang, totals, options.iterations));
	}
	const [b, c] = [counts[0]!, counts[1]!];
	return [
		{ base: b[0], cand: c[0] },
		{ base: b[1], cand: c[1] }
	];
}

/** `collections` with each picked row read against its own instruction count, a collection picked in
 * both its phases counted once. One whose count fails, and the files directly under the corpus,
 * which no directory holds alone, stay as the wall picked them. */
async function count_picked(
	runner: DriverRunner,
	binaries: ReadonlyArray<Binaries>,
	rows: ReadonlyArray<AbRow>,
	collections: ReadonlyArray<CollectionRow>
): Promise<Array<CollectionRow>> {
	const counted = new Map<string, [PairedInstructions, PairedInstructions] | null>();
	const out: Array<CollectionRow> = [];
	for (const row of collections) {
		const { lang, phase, collection } = row;
		if (row.reading !== 'warn' || collection === LOOSE_FILES) {
			out.push(row);
			continue;
		}
		const key = `${lang} ${collection}`;
		if (!counted.has(key)) {
			console.error(`perf:ab: ${key} slowed apart from the rest — counting it by itself`);
			try {
				counted.set(key, await count_collection(runner, binaries, lang, collection));
			} catch (err) {
				console.error(`perf:ab: ${key}: not counted: ${err instanceof Error ? err.message : err}`);
				counted.set(key, null);
			}
		}
		const counts = counted.get(key) ?? null;
		const total = rows.find((r) => r.lang === lang && r.phase === phase)!;
		out.push(
			counts === null || total.base_instructions === null || total.cand_instructions === null
				? row
				: with_instructions(row, counts[LANG_PHASES[lang].indexOf(phase)]!, {
						base: total.base_instructions,
						cand: total.cand_instructions
					})
		);
	}
	return out;
}

/** Whether something is at `path`, absolute, its symlinks followed. */
async function path_exists(fs_paths: FsPaths, path: string): Promise<boolean> {
	try {
		const opened = await fs_paths.open_path(path);
		return await opened.dir.exists(opened.path);
	} catch (err) {
		if (is_fs_error(err, 'not_a_directory')) return false;
		throw err;
	}
}

/**
 * Runs `perf:ab` with `args`, the arguments after the script, printing the report on stdout
 * and the progress on stderr.
 * @returns the exit code: 0 every row passes, 1 a row regressed, 2 a harness error
 */
export async function run_perf_ab_command(
	deps: PerfAbDeps,
	args: ReadonlyArray<string>
): Promise<number> {
	try {
		return await perf_ab(deps, args);
	} catch (err) {
		if (err instanceof HarnessError) {
			console.error(`perf:ab: error: ${err.message}`);
			if (err.message.startsWith('expected') || err.message.startsWith('unknown flag')) {
				console.error(USAGE);
			}
			return 2;
		}
		console.error(err);
		return 2;
	}
}

/** A side with the sha256 of each of its drivers' binaries, as the JSON output names it. */
type ReportedSide = Side & {
	binary_sha256: { format: string; strip: string; one_shot?: string };
};

/** The two report lines naming a side: its tree and binaries, then the calls its drivers make. */
function side_lines(name: 'base' | 'cand', side: ReportedSide): string {
	const { format, strip, one_shot } = side.binary_sha256;
	return (
		`${name}: ${side.label}, binary sha256 ${format}, strip ${strip}` +
		(one_shot === undefined ? '' : `, one-shot ${one_shot}`) +
		`\n      driver: ${side.api.calls}`
	);
}

/** The report line naming the corpus and the files each language measured. */
function corpus_line(
	corpus: string,
	files: Readonly<Record<string, FileSet>>,
	absent: ReadonlyArray<Lang>
): string {
	const measured = Object.entries(files).map(([lang, set]) => `${lang} ${set.files}`);
	return (
		`corpus: ${corpus} (${measured.join(', ')} files` +
		(absent.length > 0 ? `; no ${absent.join(', ')} files` : '') +
		')'
	);
}

/** Print a counts-only run's report.
 * @returns the exit code: 0 every graded row passes, 1 a row's instructions regressed */
function report_counts(
	options: Options,
	sides: ReadonlyArray<ReportedSide>,
	files: Readonly<Record<string, FileSet>>,
	absent: ReadonlyArray<Lang>,
	rows: ReadonlyArray<CountRow>,
	one_shot_rows: ReadonlyArray<CountRow> | null
): number {
	const passes = overall_passes(rows);
	const [base, cand] = [sides[0]!, sides[1]!];
	if (options.json) {
		console.log(
			JSON.stringify(
				{
					counts: true,
					base,
					cand,
					corpus: options.corpus,
					iterations: options.iterations,
					thresholds: {
						instructions_warn_pct: INSTRUCTIONS_LAYOUT_PCT,
						instructions_regression_pct: INSTRUCTIONS_REGRESSION_PCT
					},
					files,
					absent,
					rows,
					passes,
					...(one_shot_rows === null ? {} : { one_shot_rows, one_shot_note: ONE_SHOT_NOTE })
				},
				null,
				'\t'
			)
		);
	} else {
		console.log(`${side_lines('base', base)}\n${side_lines('cand', cand)}`);
		console.log(corpus_line(options.corpus, files, absent));
		console.log(
			`counts alone, --iterations ${options.iterations}: instr = instructions:u per iteration, ` +
				`fixed cost removed. Cache and branch misses don't show here; a run without --counts reads the wall.\n`
		);
		console.log(render_count_table(rows));
		console.log(
			`\nrule: Δ instr > ${INSTRUCTIONS_REGRESSION_PCT}% fails, ≥ ${INSTRUCTIONS_LAYOUT_PCT}% warns`
		);
		if (one_shot_rows !== null) {
			console.log(`\none-shot rows — ${ONE_SHOT_NOTE}\n`);
			console.log(render_count_table(one_shot_rows, { informational: true }));
		}
		console.log(
			passes ? 'perf:ab: PASS on counts alone' : 'perf:ab: FAIL — a row regressed on instructions'
		);
	}
	return passes ? 0 : 1;
}

async function perf_ab(deps: PerfAbDeps, args: ReadonlyArray<string>): Promise<number> {
	const options = parse_options(args, deps.checkout.path);
	if (options === 'help') {
		console.log(USAGE);
		return 0;
	}
	if (!(await path_exists(deps.fs_paths, options.corpus))) {
		throw new HarnessError(
			`corpus not found: ${options.corpus} — check out fuzdev/corpora beside this repo, or pass --corpus`
		);
	}
	const read_driver = async (kind: DriverKind): Promise<DriverBuild> => {
		const source = await deps.checkout.read_if_exists(DRIVERS[kind].path);
		if (source === null) {
			throw new HarnessError(`driver missing: ${resolve(deps.checkout.path, DRIVERS[kind].path)}`);
		}
		return { kind, source, hash: await sha256_hex(source) };
	};
	const drivers: DriverBuilds = {
		format: await read_driver('format'),
		strip: await read_driver('strip'),
		one_shot: options.one_shot ? await read_driver('one_shot') : null
	};

	const home = deps.home;
	if (!home) throw new HarnessError('HOME is not set');
	const cache = await deps.open_cache(options.cache ?? resolve(home, '.cache/tsv/perf_ab'));

	const load_before = deps.load_1m();
	const perf_problem = await probe_perf(deps.perf);
	const use_perf = perf_problem === null;
	if (options.counts && !use_perf) {
		throw new HarnessError(`--counts has nothing to count with: ${perf_problem}`);
	}
	if (!use_perf) {
		console.error(
			`perf:ab: ⚠️ ⚠️  NO INSTRUCTION COUNTS — ${perf_problem}.\n` +
				`perf:ab: ⚠️ ⚠️  Grading wall-clock ALONE: no layout escape and no instruction gate, so ` +
				`any row over ${WALL_REGRESSION_PCT}% fails and added work under it passes. Install \`perf\` (Debian: linux-perf) and allow ` +
				`kernel.perf_event_paranoid <= 2 for the full verdict.`
		);
	}

	const base = await resolve_ref(deps, options.base_ref);
	const cand =
		options.cand_ref === null
			? await resolve_worktree(deps, cache.dir)
			: await resolve_ref(deps, options.cand_ref);
	const sides = [base, cand] as const;
	await evict_cache(cache.dir, sides);
	if (base.key === cand.key && base.tree !== cand.tree) {
		console.error(
			`perf:ab: the sides differ only outside the build inputs — one binary, measured against itself (an A/A)`
		);
	}
	if (base.api !== cand.api) {
		console.error(
			`perf:ab: the sides call different entry points — base: ${base.api.calls}; cand: ${cand.api.calls}`
		);
	}
	const binaries: Array<Binaries> = [];
	for (const side of sides) {
		binaries.push(await build_side(deps, cache, side, drivers));
	}
	const sha256_of = async (binary: BuiltDriver): Promise<string> =>
		sha256_hex(await cache.dir.read(binary.name));
	const binary_sha256 = await Promise.all(
		binaries.map(async (b) => ({
			format: await sha256_of(b.format),
			strip: await sha256_of(b.strip),
			// only with `--one-shot`, so a run without it prints what it always did
			...(b.one_shot === null ? {} : { one_shot: await sha256_of(b.one_shot) })
		}))
	);
	const runner: DriverRunner = {
		checkout: deps.checkout,
		perf: deps.perf,
		cache: cache.dir,
		pid: deps.pid,
		options
	};

	// Which languages the corpus holds, per side, from a zero-iteration run (no timing).
	const langs: Array<Lang> = [];
	const absent: Array<Lang> = [];
	for (const lang of LANGS) {
		const [b, c] = await Promise.all(
			binaries.map((b) => run_driver(runner, binary_for(b, lang), lang, 'fixed', false))
		);
		const presence = lang_presence(b!.files, c!.files);
		if (presence === 'one_sided') {
			throw new HarnessError(
				`${lang}: ${b!.files} files on the base side, ${c!.files} on the candidate — the sides read different corpora`
			);
		}
		(presence === 'absent' ? absent : langs).push(lang);
	}
	if (langs.length === 0)
		throw new HarnessError(`no ts, svelte or css files under ${options.corpus}`);

	for (const lang of absent) {
		console.error(`perf:ab: ${lang}: no files in the corpus — not measured, no rows`);
	}

	const side_samples = (): Array<Record<Lang, SideSamples>> =>
		sides.map(() => ({
			ts: empty_samples(),
			svelte: empty_samples(),
			css: empty_samples(),
			strip: empty_samples()
		}));
	const samples = side_samples();
	const one_shot_samples = options.one_shot ? side_samples() : null;
	const round = (n: number): Promise<void> =>
		run_round(n, langs, binaries, sides, samples, one_shot_samples, runner, use_perf);

	if (options.counts) {
		await round(0);
		check_file_sets(langs, samples, one_shot_samples);
		return report_counts(
			options,
			sides.map((side, i) => ({ ...side, binary_sha256: binary_sha256[i]! })),
			Object.fromEntries(langs.map((lang) => [lang, samples[0]![lang].file_set!])),
			absent,
			grade_counts(langs, samples),
			one_shot_samples === null ? null : grade_counts(langs, one_shot_samples, ONE_SHOT_PHASES)
		);
	}

	// Read before building, so this run's own build is not what it reports; the heavy-process
	// check runs now, when that build has exited.
	await report_load(deps.pgrep, 'before', load_before, LOAD_WARN);
	let rounds = 0;
	while (rounds < options.rounds) {
		await round(rounds++);
	}
	let rows = grade(langs, samples);
	while (wants_more_rounds(rows, rounds)) {
		const ambiguous = rows
			.filter((row) => row_is_ambiguous(row) && row_is_settleable(row))
			.map((row) => `${row.lang} ${row.phase}`);
		console.error(
			`perf:ab: ${ambiguous.join(', ')} within its error of the ${WALL_REGRESSION_PCT}% line — two more rounds`
		);
		await round(rounds++);
		await round(rounds++);
		rows = grade(langs, samples);
	}
	const unsettled = unsettled_rows(rows);
	for (const row of unsettled) {
		console.error(
			`perf:ab: ${row.lang} ${row.phase}: ${format_pct(row.wall_pct)} sits within its error ` +
				`(±${wall_delta_error(row).toFixed(3)} points) of the ${WALL_REGRESSION_PCT}% line, ` +
				`which rounds up to the ${MAX_ROUNDS}-round cap could not narrow enough — graded on the point estimate`
		);
	}
	const load_after = deps.load_1m();
	await report_load(deps.pgrep, 'after', load_after, LOAD_WARN_AFTER);

	check_file_sets(langs, samples, one_shot_samples);
	// informational: graded by the same rule for the table, never part of the verdict
	const one_shot_rows =
		one_shot_samples === null ? null : grade(langs, one_shot_samples, ONE_SHOT_PHASES);
	const noisy = noisy_rows(rows);
	for (const row of noisy) {
		console.error(
			`perf:ab: ⚠️  ${row.lang} ${row.phase}: a side's round spread exceeds ${NOISY_SPREAD_PCT}% ` +
				`(base ±${row.base_wall_spread_pct.toFixed(2)}%, cand ±${row.cand_wall_spread_pct.toFixed(2)}%) — ` +
				`the machine was noisy; re-run it quiet before trusting the wall column`
		);
	}
	const picked = read_collection_rows(langs, samples);
	const collections = use_perf ? await count_picked(runner, binaries, rows, picked) : picked;
	const collection_report = collection_lines(collections);
	const passes = overall_passes(rows);
	const sign_offs = sign_off_rows(rows);
	const layout = layout_reading(rows);
	const layout_line =
		layout === null
			? null
			: `perf:ab: layout reading: ${layout.lang} ${layout.phase} moved ${format_pct(layout.wall_pct)} ` +
				`on flat instructions (${format_pct(layout.instructions_pct!)}) — the wall move code ` +
				`placement alone gave these two builds`;
	const sign_off_line = (row: AbRow): string =>
		`perf:ab: ${row.lang} ${row.phase}: FAIL on wall (${format_pct(row.wall_pct)}) with instructions ` +
		`inside the WARN band (${format_pct(row.instructions_pct!)}), the wall ` +
		`${(row.wall_pct - row.instructions_pct!).toFixed(3)} points beyond them — SIGN-OFF: the ` +
		`instruction rise is the real cost; accept it or fix it. A re-run re-rolls only the wall, so ` +
		`it cannot clear this (docs/performance_method.md §Gating a change against a base)`;

	if (options.json) {
		if (layout_line !== null) console.error(layout_line);
		for (const row of sign_offs) console.error(sign_off_line(row));
		for (const line of collection_report) console.error(line);
		console.log(
			JSON.stringify(
				{
					base: { ...base, binary_sha256: binary_sha256[0] },
					cand: { ...cand, binary_sha256: binary_sha256[1] },
					corpus: options.corpus,
					rounds,
					iterations: options.iterations,
					instructions: use_perf,
					thresholds: {
						wall_pct: WALL_REGRESSION_PCT,
						instructions_layout_pct: INSTRUCTIONS_LAYOUT_PCT,
						instructions_regression_pct: INSTRUCTIONS_REGRESSION_PCT,
						sign_off_excess_pct: SIGN_OFF_EXCESS_PCT,
						noisy_spread_pct: NOISY_SPREAD_PCT,
						collection_excess_pct: COLLECTION_EXCESS_PCT,
						collection_excess_errors: COLLECTION_EXCESS_ERRORS,
						collection_floor_us: COLLECTION_FLOOR_US,
						collection_unexplained_pct: COLLECTION_UNEXPLAINED_PCT
					},
					load_before,
					load_after,
					files: Object.fromEntries(langs.map((lang) => [lang, samples[0]![lang].file_set])),
					absent,
					noisy: noisy.map((row) => `${row.lang} ${row.phase}`),
					unsettled: unsettled.map((row) => `${row.lang} ${row.phase}`),
					sign_off: sign_offs.map((row) => `${row.lang} ${row.phase}`),
					layout_reading:
						layout === null
							? null
							: { row: `${layout.lang} ${layout.phase}`, wall_pct: layout.wall_pct },
					cycles: cycles_by_row(langs, samples),
					rows,
					passes,
					collections,
					...(one_shot_rows === null
						? {}
						: {
								one_shot_files: Object.fromEntries(
									langs.map((lang) => [lang, one_shot_samples![0]![lang].file_set])
								),
								one_shot_cycles: cycles_by_row(langs, one_shot_samples!, ONE_SHOT_PHASES),
								one_shot_rows,
								one_shot_note: ONE_SHOT_NOTE
							})
				},
				null,
				'\t'
			)
		);
	} else {
		console.log(
			`${side_lines('base', { ...base, binary_sha256: binary_sha256[0]! })}\n` +
				side_lines('cand', { ...cand, binary_sha256: binary_sha256[1]! })
		);
		const files = Object.fromEntries(langs.map((lang) => [lang, samples[0]![lang].file_set!]));
		console.log(corpus_line(options.corpus, files, absent));
		console.log(
			`${rounds} interleaved rounds${rounds > options.rounds ? ` (${options.rounds} + ${rounds - options.rounds} for an ambiguous row)` : ''} × ` +
				`--iterations ${options.iterations}. wall = median across rounds, ± = its median absolute deviation; ` +
				`Δ wall = median of the per-round paired deltas, ± = their median absolute deviation (points). ` +
				`instr = instructions:u per iteration, fixed cost removed.\n`
		);
		console.log(render_table(rows));
		console.log(
			`\nrule: Δ wall > ${WALL_REGRESSION_PCT}% fails unless |Δ instr| < ${INSTRUCTIONS_LAYOUT_PCT}% ` +
				`(LAYOUT); Δ instr > ${INSTRUCTIONS_REGRESSION_PCT}% fails whatever the wall; ` +
				`Δ instr ≥ ${INSTRUCTIONS_LAYOUT_PCT}% under a passing wall warns; a wall FAIL with Δ instr ` +
				`in that band and Δ wall − Δ instr ≤ ${SIGN_OFF_EXCESS_PCT} points is a SIGN-OFF` +
				(use_perf ? '' : ' — NO INSTRUCTION COUNTS THIS RUN: wall alone')
		);
		if (layout_line !== null) console.log(layout_line);
		for (const row of sign_offs) console.log(sign_off_line(row));
		for (const line of collection_report) console.log(line);
		if (one_shot_rows !== null) {
			console.log(`\none-shot rows — ${ONE_SHOT_NOTE}\n`);
			console.log(render_table(one_shot_rows, { informational: true }));
		}
		console.log(passes ? 'perf:ab: PASS' : 'perf:ab: FAIL — a row regressed');
	}
	return passes ? 0 : 1;
}
