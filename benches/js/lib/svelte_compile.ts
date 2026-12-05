/**
 * The compile bench's rows: stock Svelte's compiler against the svelte-tsv fork's, which
 * parses with `@fuzdev/tsv/parse` and a JS adapter in place of acorn.
 *
 * Both compilers are loaded from SOURCE, out of the sibling `../svelte-tsv` checkout: the
 * fork at its `packages/svelte`, stock at the detached `tmp/stock` worktree of the fork's
 * base tag (the fork README's §The difference analysis creates it). Each side resolves its
 * own dependencies from its own install, so the fork's `@fuzdev/tsv` is the PUBLISHED
 * package it pins, not this checkout's build.
 *
 * The groups follow the harness's `<operation>/<language>` grammar, the operation naming
 * what the compiler is asked to do (`compile-client`, `compile-server`, and
 * `compile-parse`, the parse phase alone); the rows are named for the package a consumer
 * calls (`svelte`, `svelte-tsv`, and `tsv+locations`, the one tsv call the fork's adapter
 * makes).
 *
 * The pure half (paths, the version guard, the groups, the intersection) is graded by
 * `svelte_compile_test.ts`; the loader (`init_compile_row_task`) is what a row's process
 * calls.
 *
 * @module
 */

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, realpathSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

/** What the compiler is asked to do — the operation half of a group's name. */
export type CompileOperation = 'compile-client' | 'compile-server' | 'compile-parse';

/**
 * A row: `svelte` is stock's call, `svelte-tsv` the fork's, and `tsv+locations` the
 * `parse_svelte(source, {locations: true})` call the fork's adapter makes, alone — the
 * fork's parse row minus it is the adapter's cost.
 */
export type CompileRowName = 'svelte' | 'svelte-tsv' | 'tsv+locations';

/** Which checkout a row loads its code from. */
export type SvelteSideName = 'stock' | 'fork';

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
		rows: ['svelte', 'svelte-tsv'],
		compile_options: { generate: 'client', dev: false, css: 'external' }
	},
	{
		operation: 'compile-server',
		name: 'compile-server/svelte',
		rows: ['svelte', 'svelte-tsv'],
		compile_options: { generate: 'server', dev: false, css: 'external' }
	},
	{
		operation: 'compile-parse',
		name: 'compile-parse/svelte',
		rows: ['svelte', 'svelte-tsv', 'tsv+locations'],
		compile_options: null
	}
];

/** The row every group's ratios are read against. */
export const COMPILE_BASELINE_ROW: CompileRowName = 'svelte';

/** The checkout a row's code comes from. */
export const row_side = (name: CompileRowName): SvelteSideName =>
	name === 'svelte' ? 'stock' : 'fork';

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
	/** Absolute path of the row's side's `packages/svelte`, as the orchestrator resolved it. */
	package_dir: string;
}

/** The two sides' `packages/svelte` directories, under the sibling checkout. */
export interface SvelteTsvPaths {
	checkout: string;
	fork: string;
	stock: string;
}

/** The tsv checkout's root, from this module's own location. */
export const TSV_ROOT = fileURLToPath(new URL('../../../', import.meta.url));

/**
 * The sibling `svelte-tsv` checkout's two sides.
 *
 * @param tsv_root - the tsv checkout (its sibling is `svelte-tsv`)
 */
export const svelte_tsv_paths = (tsv_root: string): SvelteTsvPaths => {
	const checkout = join(tsv_root, '..', 'svelte-tsv');
	return {
		checkout,
		fork: join(checkout, 'packages', 'svelte'),
		stock: join(checkout, 'tmp', 'stock', 'packages', 'svelte')
	};
};

/**
 * The fork's base tag, which the stock worktree checks out. Named here only for the setup
 * hint: the version guard reads the two `package.json` versions, not this.
 */
export const SVELTE_TSV_BASE_TAG = 'svelte@5.57.2';

/** The setup commands the fork's README documents, for a missing checkout or worktree. */
export const svelte_tsv_setup_hint = (paths: SvelteTsvPaths): string =>
	[
		`  git clone https://github.com/ryanatkn/svelte-tsv ${paths.checkout} && (cd ${paths.checkout} && pnpm install)`,
		`  cd ${paths.checkout}`,
		`  git worktree add --detach tmp/stock ${SVELTE_TSV_BASE_TAG}  # fetch the tag first if it is missing`,
		`  (cd tmp/stock && pnpm install)`
	].join('\n');

/**
 * Why a side cannot be loaded, or `null` when both can: each side's `package.json` and
 * compiler entry must exist, and each its install (an absent `node_modules` fails the
 * first import with a resolution error far from the cause).
 */
export const missing_sides = (
	paths: SvelteTsvPaths,
	exists: (path: string) => boolean = existsSync
): string[] => {
	const missing: string[] = [];
	for (const [side, dir] of [
		['fork', paths.fork],
		['stock', paths.stock]
	] as const) {
		for (const file of ['package.json', 'src/compiler/index.js', 'node_modules']) {
			if (!exists(join(dir, file))) missing.push(`${side}: ${join(dir, file)}`);
		}
	}
	return missing;
};

/** What the report says about one side. */
export interface SvelteSide {
	side: SvelteSideName;
	package_dir: string;
	/** `packages/svelte/package.json` `version`. */
	version: string;
	/** The checkout's `HEAD` (full sha), `null` when git cannot say. */
	commit: string | null;
	/** Whether `packages/svelte` has uncommitted changes — the numbers are then not the commit's. */
	dirty: boolean;
	/** The `@fuzdev/tsv` version this side resolves, `null` when it has none (stock). */
	tsv_version: string | null;
}

/** Read one side's identity from disk and git. */
export const read_svelte_side = (side: SvelteSideName, package_dir: string): SvelteSide => {
	const pkg = JSON.parse(readFileSync(join(package_dir, 'package.json'), 'utf8')) as {
		version?: unknown;
	};
	const git = (args: string[]): string | null => {
		try {
			return execFileSync('git', ['-C', package_dir, ...args], {
				encoding: 'utf8',
				stdio: ['ignore', 'pipe', 'ignore']
			}).trim();
		} catch {
			return null;
		}
	};
	const status = git(['status', '--porcelain', '--', '.']);
	return {
		side,
		package_dir,
		version: typeof pkg.version === 'string' ? pkg.version : '',
		commit: git(['rev-parse', 'HEAD']),
		dirty: status === null ? false : status !== '',
		tsv_version: read_tsv_version(package_dir)
	};
};

/** The `@fuzdev/tsv` version a side resolves, or `null` when it resolves none. */
const read_tsv_version = (package_dir: string): string | null => {
	try {
		const require = createRequire(join(package_dir, 'package.json'));
		const pkg = JSON.parse(readFileSync(require.resolve('@fuzdev/tsv/package.json'), 'utf8')) as {
			version?: unknown;
		};
		return typeof pkg.version === 'string' ? pkg.version : null;
	} catch {
		return null;
	}
};

/**
 * The version guard: the two sides must be the same Svelte release, or the comparison
 * times the fork's parser together with whatever else moved between two releases.
 * Returns why they disagree, or `null` when they agree.
 */
export const check_side_versions = (
	stock: Pick<SvelteSide, 'version' | 'package_dir'>,
	fork: Pick<SvelteSide, 'version' | 'package_dir'>
): string | null => {
	if (stock.version === '' || fork.version === '') {
		return (
			`a side's packages/svelte/package.json carries no version ` +
			`(stock: '${stock.version}', fork: '${fork.version}')`
		);
	}
	if (stock.version !== fork.version) {
		return (
			`stock Svelte is ${stock.version} (${stock.package_dir}) but the fork is ` +
			`${fork.version} (${fork.package_dir}) — re-create the stock worktree at the fork's ` +
			`base tag so the two sides differ by the parser alone`
		);
	}
	return null;
};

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
 * Load one row's code and return its call. Imports from the row's side only, so a row's
 * process holds one compiler.
 *
 * - a `compile()` row calls the public `compile` with its group's options;
 * - the `svelte` and `svelte-tsv` parse rows call the internal `parse`
 *   (`phases/1-parse/index.js`), behind the `state.reset` that `compile()` makes first —
 *   without it, module state such as the warnings list would carry from one call to the
 *   next, and `parse` reads the filename and warning filter it sets;
 * - `tsv+locations` calls the fork's own `@fuzdev/tsv/parse` as its adapter does, and
 *   throws on a source that does not parse, as the adapter does.
 */
export const init_compile_row_task = async (row: CompileRowIdentity): Promise<CompileRowTask> => {
	const group = COMPILE_GROUPS.find((g) => g.operation === row.operation);
	if (!group || !group.rows.includes(row.name)) {
		throw new Error(`the compile bench defines no row '${row.name}' in '${row.operation}/svelte'`);
	}
	const import_from = (relative: string): Promise<Record<string, any>> =>
		import(pathToFileURL(join(row.package_dir, relative)).href);

	if (row.name === 'tsv+locations') {
		const require = createRequire(join(row.package_dir, 'package.json'));
		// `@fuzdev/tsv` resolves its own `exports`; resolve the package root and import the
		// subpath by its file, which is what the fork's own import loads
		const pkg_root = realpathSync(join(require.resolve('@fuzdev/tsv/package.json'), '..'));
		const { parse_svelte } = (await import(pathToFileURL(join(pkg_root, 'parse.js')).href)) as {
			parse_svelte: (
				source: string,
				options: { locations: true }
			) => { ok: true; ast: unknown } | { ok: false; error: { message: string } };
		};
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

	if (group.compile_options === null) {
		const { parse } = await import_from('src/compiler/phases/1-parse/index.js');
		const state = await import_from('src/compiler/state.js');
		return {
			name: row.name,
			is_async: false,
			run: (source) => {
				state.reset({ warning: undefined, filename: COMPILE_FILENAME });
				return parse(strip_bom(source));
			}
		};
	}

	const { compile } = await import_from('src/compiler/index.js');
	const options = { ...group.compile_options, filename: COMPILE_FILENAME };
	return {
		name: row.name,
		is_async: false,
		run: (source) => compile(source, options)
	};
};
