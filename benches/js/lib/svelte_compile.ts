/**
 * The compile bench's rows: the bench's pinned Svelte, stock, against the same Svelte with
 * tsv's parse swapped in (`svelte_swap.ts`, the hook and adapter `npm run compile:via-tsv`
 * grades).
 *
 * Both sides are one Svelte install (`BENCH_SVELTE_DIR`, the bench's exact `svelte` pin), so
 * they are the same release by construction and differ by the parse phase alone. tsv's side is
 * this checkout's build: the profile-guided N-API addon every native bench row loads, behind
 * the npm facade's `parse_svelte`.
 *
 * The groups follow the harness's `<operation>/<language>` grammar, the operation naming
 * what the compiler is asked to do (`compile-client`, `compile-server`, and
 * `compile-parse`, the parse phase alone); the rows are named for what a consumer calls
 * (`svelte`, `svelte+tsv` — Svelte with tsv's parse — and `tsv+locations`, the one tsv call
 * the adapter makes).
 *
 * The pure half (the groups, the sides, the intersection) is graded by
 * `svelte_compile_test.ts`; the loader (`init_compile_row_task`) is what a row's process
 * calls.
 *
 * @module
 */

import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import type { SvelteSwapParse } from './svelte_swap.ts';

/** What the compiler is asked to do — the operation half of a group's name. */
export type CompileOperation = 'compile-client' | 'compile-server' | 'compile-parse';

/**
 * A row: `svelte` is stock's call, `svelte+tsv` the same call with tsv's parse swapped in,
 * and `tsv+locations` the `parse_svelte(source, {locations: true})` call the adapter makes,
 * alone — the swapped parse row minus it is the adapter's cost.
 */
export type CompileRowName = 'svelte' | 'svelte+tsv' | 'tsv+locations';

/** Whether a row runs stock Svelte or tsv's code. */
export type SvelteSideName = 'stock' | 'tsv';

/** One group of the compile bench. */
export interface CompileGroup {
	operation: CompileOperation;
	/** `<operation>/svelte` — the harness's group grammar. */
	name: string;
	/** The rows, in registration order (the order `pass_order` rotates). */
	rows: CompileRowName[];
	/**
	 * The options every `compile()` row of the group passes, `null` for the parse group.
	 * The profiles are what `@sveltejs/vite-plugin-svelte` passes for a production build
	 * (`dev: false`, `css: 'external'` when it emits CSS, no `modernAst`, so the legacy
	 * AST conversion runs as it does in every real compile).
	 */
	compile_options: Record<string, unknown> | null;
}

/** Every group, in run order. Dev mode would be one more entry (`dev: true`). */
export const COMPILE_GROUPS: readonly CompileGroup[] = [
	{
		operation: 'compile-client',
		name: 'compile-client/svelte',
		rows: ['svelte', 'svelte+tsv'],
		compile_options: { generate: 'client', dev: false, css: 'external' }
	},
	{
		operation: 'compile-server',
		name: 'compile-server/svelte',
		rows: ['svelte', 'svelte+tsv'],
		compile_options: { generate: 'server', dev: false, css: 'external' }
	},
	{
		operation: 'compile-parse',
		name: 'compile-parse/svelte',
		rows: ['svelte', 'svelte+tsv', 'tsv+locations'],
		compile_options: null
	}
];

/** The row every group's ratios are read against. */
export const COMPILE_BASELINE_ROW: CompileRowName = 'svelte';

/** Whose code a row runs: stock Svelte, or tsv's (the swap, or tsv's call alone). */
export const row_side = (name: CompileRowName): SvelteSideName =>
	name === 'svelte' ? 'stock' : 'tsv';

/**
 * The filename every `compile()` row passes. Constant, so a row's timed call needs nothing
 * but the source the harness hands it; the two sides hash and name the component from the
 * same string either way.
 */
export const COMPILE_FILENAME = 'Component.svelte';

/** One timed compile row, as its process is told to load it (`RowSpec.row`). */
export interface CompileRowIdentity {
	operation: CompileOperation;
	language: 'svelte';
	name: CompileRowName;
	/** The Svelte package directory every row compiles with (`BENCH_SVELTE_DIR`, resolved). */
	svelte_dir: string;
}

/** The bench's pinned Svelte — the `svelte` its `package.json` pins exactly. */
export const BENCH_SVELTE_DIR = fileURLToPath(new URL('../node_modules/svelte', import.meta.url));

/** A file one or more rows of a group failed, which leaves the group's set. */
export interface DroppedFile {
	path: string;
	/** Each failing row's error message. */
	errors: Partial<Record<CompileRowName, string>>;
}

/**
 * The harness's intersection rule, for one group: a file any row failed leaves the set
 * every row of the group is timed on, so each row sweeps the same files.
 *
 * @param paths - the group's candidate files, in corpus order
 * @param failures - per row, the paths it failed and why
 * @returns the kept paths in corpus order, and each dropped file with its rows' errors
 */
export const intersect_accepted = (
	paths: ReadonlyArray<string>,
	failures: ReadonlyMap<CompileRowName, ReadonlyMap<string, string>>
): { kept: string[]; dropped: DroppedFile[] } => {
	const kept: string[] = [];
	const dropped: DroppedFile[] = [];
	for (const path of paths) {
		const errors: Partial<Record<CompileRowName, string>> = {};
		let failed = false;
		for (const [row, row_failures] of failures) {
			const error = row_failures.get(path);
			if (error !== undefined) {
				errors[row] = error;
				failed = true;
			}
		}
		if (failed) dropped.push({ path, errors });
		else kept.push(path);
	}
	return { kept, dropped };
};

/** What a compile row's process times — the fields `bench_row.ts` reads of a task. */
export interface CompileRowTask {
	name: CompileRowName;
	is_async: false;
	run: (source: string) => unknown;
}

/** Svelte's `compile` strips a leading BOM before parsing; the parse row does what it does. */
const strip_bom = (source: string): string =>
	source.charCodeAt(0) === 0xfeff ? source.slice(1) : source;

/**
 * How a process loads its compile rows.
 *
 * `install_swap` installs the swap's hooks before any compiler module loads. A process timing
 * one row installs them only for a tsv row, so a stock row's process runs Svelte with no hook
 * at all; the pre-flight process, which runs every row, installs them first — a module already
 * loaded is not resolved again, so a stock import ahead of the install would leave the
 * swapped rows compiling stock.
 */
export interface CompileRowLoad {
	install_swap: boolean;
}

/** The facade's `parse_svelte` over the profile-guided addon, loaded once per process. */
let tsv_parse: Promise<(source: string, options: { locations: true }) => unknown> | null = null;
const load_tsv_parse = (): NonNullable<typeof tsv_parse> =>
	(tsv_parse ??= (async () => {
		const { NapiImplementation } = await import('./napi.ts');
		const { publish_parse } = await import('./tsv_api.ts');
		const napi = new NapiImplementation();
		await napi.init();
		return publish_parse(napi.engine).parse_svelte as (
			source: string,
			options: { locations: true }
		) => unknown;
	})());

/**
 * Load one row's code and return its call.
 *
 * - a `compile()` row calls the public `compile` with its group's options — `svelte+tsv`
 *   with the swap's parse set for the call, `svelte` with it unset;
 * - the `svelte` and `svelte+tsv` parse rows call the internal `parse`
 *   (`phases/1-parse/index.js`, the override when the swap is installed), behind the
 *   `state.reset` that `compile()` makes first — without it, module state such as the
 *   warnings list would carry from one call to the next, and `parse` reads the filename and
 *   warning filter it sets;
 * - `tsv+locations` calls the facade's `parse_svelte` as the adapter does, and throws on a
 *   source that does not parse, as the adapter does.
 */
export const init_compile_row_task = async (
	row: CompileRowIdentity,
	load: CompileRowLoad
): Promise<CompileRowTask> => {
	const group = COMPILE_GROUPS.find((g) => g.operation === row.operation);
	if (!group || !group.rows.includes(row.name)) {
		throw new Error(`the compile bench defines no row '${row.name}' in '${row.operation}/svelte'`);
	}
	const swap = await import('./svelte_swap.ts');
	const svelte_dir = load.install_swap ? swap.install_svelte_swap(row.svelte_dir) : row.svelte_dir;
	if (row.name !== 'svelte' && !load.install_swap) {
		throw new Error(`the '${row.name}' row needs the swap installed`);
	}

	if (row.name === 'tsv+locations') {
		const parse_svelte = (await load_tsv_parse()) as (
			source: string,
			options: { locations: true }
		) => { ok: true; ast: unknown } | { ok: false; error: { message: string } };
		return {
			name: row.name,
			is_async: false,
			run: (source) => {
				const parsed = parse_svelte(source, { locations: true });
				if (!parsed.ok) throw new Error(parsed.error.message);
				return parsed.ast;
			}
		};
	}

	const facade_parse: SvelteSwapParse | null =
		row.name === 'svelte+tsv' ? ((await load_tsv_parse()) as SvelteSwapParse) : null;
	/** The parse the row's calls set — the facade's, or a counting wrapper for the self-check. */
	let parse_svelte = facade_parse;
	/** Run `f` with the row's parse set, so a stock row in a swapped process stays stock. */
	const with_parse = <T>(f: () => T): T => {
		swap.svelte_swap.parse_svelte = parse_svelte;
		try {
			return f();
		} finally {
			swap.svelte_swap.parse_svelte = null;
		}
	};
	const import_from = (relative: string): Promise<Record<string, any>> =>
		import(pathToFileURL(join(svelte_dir, relative)).href);

	let run: (source: string) => unknown;
	if (group.compile_options === null) {
		const { parse } = await import_from('src/compiler/phases/1-parse/index.js');
		const state = await import_from('src/compiler/state.js');
		run = (source) =>
			with_parse(() => {
				state.reset({ warning: undefined, filename: COMPILE_FILENAME });
				return parse(strip_bom(source));
			});
	} else {
		const { compile } = await swap.import_svelte_compiler(svelte_dir);
		const options = { ...group.compile_options, filename: COMPILE_FILENAME };
		run = (source) => with_parse(() => compile(source, options));
	}

	// The swap's self-check, untimed: a hook that failed to take (the compiler imported ahead of
	// the install) leaves the row compiling stock, which would publish stock's time as tsv's.
	if (facade_parse !== null) {
		let tsv_parses = 0;
		parse_svelte = (source, options) => {
			tsv_parses++;
			return facade_parse(source, options);
		};
		run(SWAP_PROBE_SOURCE);
		parse_svelte = facade_parse;
		if (tsv_parses !== 1) {
			throw new Error(
				`the '${row.name}' row did not parse through tsv (${tsv_parses} tsv call(s) for one ` +
					'compile) — the parse swap did not take'
			);
		}
	}
	return { name: row.name, is_async: false, run };
};

/** The component the swap's self-check compiles once per `svelte+tsv` process. */
const SWAP_PROBE_SOURCE = '<p>{1}</p>';
