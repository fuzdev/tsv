/**
 * The Svelte parse swap: run Svelte's own compiler with tsv as its parser, editing no Svelte
 * source. Shared by `npm run compile:via-tsv` (`compile_via_tsv.ts`, the check) and
 * `npm run bench:compile` (`lib/svelte_compile.ts`, the bench).
 *
 * **The seam.** Svelte ships its compiler as source (`svelte/compiler` resolves to
 * `src/compiler/index.js`), so a module-customization hook (`module.registerHooks`) can
 * redirect the compiler's own import of `phases/1-parse/index.js` to an override
 * (`svelte_swap_parse.js`) that re-exports everything stock exports and replaces `parse`.
 * The override, and the adapter it calls (`svelte_swap_adapter.js`), are SERVED by the load
 * hook at URLs inside the patched Svelte's `phases/1-parse/` — so their relative imports
 * (`../../errors.js`, `../nodes.js`, …) resolve to that very Svelte instance, never another
 * copy. The redirect is by resolved URL, so it reaches only the one Svelte at `svelte_dir`.
 *
 * **One instance.** The override dispatches on `svelte_swap.parse_svelte`: `null` runs
 * stock's `parse`, a function runs tsv's. Both sides then share every module of one Svelte,
 * so the only difference between them is the parse phase — which is the claim under test.
 * `compile()` resets the compiler's module state (`state.reset`) on every call, the reentrancy
 * every build tool relies on, so nothing carries from one side's call to the other's. The
 * bench still times each side in its own process (its rows always are); a stock row there
 * never sets the parse, so it runs Svelte's unpatched `parse`.
 *
 * **The tsv side** is whatever `parse_svelte` the caller hands in — the npm facade's call
 * over this checkout's build (`publish_parse` over a `NapiImplementation`), never a
 * published package.
 *
 * **Version guard.** The adapter copies three parse-time checks stock Svelte keeps private
 * (`svelte_swap_adapter.js`); `install_svelte_swap` refuses any Svelte but
 * `ADAPTER_SVELTE_VERSION`, so a pin bump re-reads them before anything compiles.
 *
 * @module
 */

import { readFileSync, realpathSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

/**
 * The Svelte release the adapter's copied checks were read from. A Svelte pin bump
 * (`crates/tsv_debug/sidecar/package.json`, `benches/js/package.json`) moves this after
 * re-reading them against the new release (docs/benchmarks.md §Canonical baseline is coupled).
 */
export const ADAPTER_SVELTE_VERSION = '5.57.3';

/** The specifier the override imports the swap's state by, mapped to this module. */
export const SWAP_STATE_SPECIFIER = '#tsv-svelte-swap';

/** The facade's `parse_svelte`, as the adapter calls it. */
export type SvelteSwapParse = (
	source: string,
	options: { locations: true }
) => { ok: true; ast: unknown } | { ok: false; error: { message: string; start: number } };

/**
 * The swap's state, read by the override on every `parse` call: tsv's parse while set, stock
 * Svelte's while `null`.
 */
export const svelte_swap: { parse_svelte: SvelteSwapParse | null } = { parse_svelte: null };

/** The URLs the hooks key on, for one Svelte package directory. */
export interface SvelteSwapUrls {
	/** Stock `phases/1-parse/index.js` — every import of it resolves to `override`. */
	parse_index: string;
	/** The served override (`svelte_swap_parse.js`). */
	override: string;
	/** The served adapter (`svelte_swap_adapter.js`). */
	adapter: string;
}

/** @param svelte_dir - the Svelte package directory, symlinks resolved */
export const svelte_swap_urls = (svelte_dir: string): SvelteSwapUrls => {
	const dir = pathToFileURL(join(svelte_dir, 'src/compiler/phases/1-parse')).href;
	return {
		parse_index: `${dir}/index.js`,
		override: `${dir}/__tsv_parse.js`,
		adapter: `${dir}/__tsv_adapter.js`
	};
};

/**
 * Where the resolve hook sends a specifier, or `null` to leave it to Node.
 *
 * The state specifier is this module; a relative or `file:` specifier landing on stock's
 * `phases/1-parse/index.js` (with no query — `?tsv-stock` is the override's own way back to
 * stock) is the override; one landing on a served module is itself, since no file backs it.
 *
 * @param specifier - as imported
 * @param parent_url - the importer's URL, if any
 * @param urls - `svelte_swap_urls` of the patched Svelte
 * @param state_url - this module's URL
 */
export const resolve_swap_url = (
	specifier: string,
	parent_url: string | undefined,
	urls: SvelteSwapUrls,
	state_url: string
): string | null => {
	if (specifier === SWAP_STATE_SPECIFIER) return state_url;
	let url: string;
	if (specifier.startsWith('file:')) {
		url = specifier;
	} else if (
		parent_url !== undefined &&
		(specifier.startsWith('./') || specifier.startsWith('../'))
	) {
		url = new URL(specifier, parent_url).href;
	} else {
		return null;
	}
	if (url === urls.parse_index) return urls.override;
	if (url === urls.override || url === urls.adapter) return url;
	return null;
};

/**
 * Why the Svelte at `version` cannot take the swap, or `null` when it can.
 * @param version - the Svelte package's `version`
 */
export const check_adapter_version = (version: string): string | null =>
	version === ADAPTER_SVELTE_VERSION
		? null
		: `the tsv parse swap's adapter copies Svelte ${ADAPTER_SVELTE_VERSION}'s parse-time checks, ` +
			`but this Svelte is ${version || '(no version)'}: re-read the copied checks in ` +
			`benches/js/lib/svelte_swap_adapter.js against it, then move ADAPTER_SVELTE_VERSION ` +
			`(benches/js/lib/svelte_swap.ts)`;

let installed: string | null = null;

/**
 * Install the swap's hooks over the Svelte package at `svelte_dir`, once per process. Until
 * `svelte_swap.parse_svelte` is set, that Svelte compiles exactly as stock.
 *
 * Must run before that Svelte's compiler is first imported: a module already loaded is not
 * resolved again.
 *
 * @param svelte_dir - the Svelte package directory (holding its `package.json`)
 * @returns the package directory with symlinks resolved — import the compiler from there
 * @throws if the Svelte is not `ADAPTER_SVELTE_VERSION`, or a swap is already installed over
 * another Svelte
 */
export const install_svelte_swap = (svelte_dir: string): string => {
	const dir = realpathSync(svelte_dir);
	if (installed !== null) {
		if (installed === dir) return dir;
		throw new Error(`the tsv parse swap is already installed over ${installed}, not ${dir}`);
	}
	const { version } = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8')) as {
		version?: string;
	};
	const refused = check_adapter_version(version ?? '');
	if (refused !== null) throw new Error(refused);

	const urls = svelte_swap_urls(dir);
	const served = new Map([
		[urls.override, new URL('./svelte_swap_parse.js', import.meta.url)],
		[urls.adapter, new URL('./svelte_swap_adapter.js', import.meta.url)]
	]);
	registerHooks({
		resolve(specifier, context, next) {
			const url = resolve_swap_url(specifier, context.parentURL, urls, import.meta.url);
			return url === null ? next(specifier, context) : { url, shortCircuit: true };
		},
		load(url, context, next) {
			const file = served.get(url);
			if (file === undefined) return next(url, context);
			return { format: 'module', source: readFileSync(file, 'utf8'), shortCircuit: true };
		}
	});
	installed = dir;
	return dir;
};

/**
 * Import the compiler of the Svelte at `svelte_dir` by file — `src/compiler/index.js`, what
 * `svelte/compiler` resolves to — so the import goes through the swap's hooks when installed.
 */
export const import_svelte_compiler = async (
	svelte_dir: string
): Promise<{ compile: (source: string, options: object) => SvelteCompileResult }> =>
	(await import(pathToFileURL(join(svelte_dir, 'src/compiler/index.js')).href)) as {
		compile: (source: string, options: object) => SvelteCompileResult;
	};

/** The fields of `compile()`'s result the swap's callers read. */
export interface SvelteCompileResult {
	js: { code: string };
	css: { code: string } | null;
	warnings: Array<{ code: string; message: string; start?: { character: number } }>;
	/** `runes` is the mode the component was compiled in, passed or inferred. */
	metadata: { runes: boolean };
}
