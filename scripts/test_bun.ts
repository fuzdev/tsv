/**
 * The parse-failure table (`scripts/parse_failure_suite.ts`) over the staged npm packages under
 * BUN, for both engines — the one supported runtime no other package suite runs. Each engine BUILDS
 * the failure it returns (`failure_result` in `crates/tsv_wasm/src/lib.rs` and in
 * `crates/tsv_napi/src/lib.rs`), and the facade hands it back as it is, so what a Bun caller reads
 * is the object the engine built through JavaScriptCore's own object and N-API paths: its keys,
 * their order, its span and `loc` are graded here and nowhere else under Bun. The type strip's API
 * table (`scripts/strip_suite.ts`) rides along over the two packages that carry the strip, since
 * its refusal is built the same way, and so does the import-records table
 * (`scripts/imports_suite.ts`), whose failures are the same object. Every package that parses also
 * runs the tape route (`register_tape_route_suite`): `parse_<lang>` decodes a tape handed over as a
 * typed array — over the native addon a copy napi-rs makes into a buffer JavaScriptCore allocates,
 * a path only a Bun run exercises — into the tree the same package decodes under Node, key order
 * included (a `node` child of the suite; Node's decode is held to the native wire by the package
 * suites). Where a root formats, its parse family is imported from the `./parse` entry beside it.
 *
 * Narrow by design. The package suites themselves run under `bun test` nearly whole, but
 * their CLI and resolution rows assert Node's own behavior; this registers the shared
 * table alone, its rows and assertions unforked. Each package is imported the way a Bun
 * consumer imports it — by bare specifier, through a temp `node_modules` — so the entry
 * Bun's export conditions pick is the one graded (the auto-init `node` entry; the lazy
 * `default` one would throw `WASM not initialized` on the first row).
 *
 * One file, two roles, split on `process.versions.bun`: run by Node (`npm run test:bun`) it
 * is the launcher — it names the
 * packages, spawns `bun test` on itself, and warn-skips, exiting 0, where no `bun` is on the
 * PATH — or, with `--require-bun` (what a publish `--wetrun` passes), fails; run by
 * `bun test` it is the suite. Positional
 * arguments (`format`, `parse`, `all`, `napi`) name exactly the packages graded, each
 * required; none grades all four. A missing or stale staging fails like the package
 * suites' (`scripts/check_staged_freshness.ts`, `BENCH_STALE_OK=1` the same override).
 *
 * Node's own `node:*` modules and relative files only, never a package, under both
 * runtimes: CI runs the launcher on Windows and macOS (`test:napi:npm` in the `platforms`
 * job) and in the `artifacts` job, none of which installs `node_modules`
 * (docs/tasks.md §`test:bun`). `bun` is the bare name on `PATH`, run with the whole
 * environment.
 *
 * Usage: npm run test:bun -- [--require-bun] [format|parse|all|napi ...]
 * Prerequisite: the named stagings — npm run build:npm:<variant>, build:napi:packages
 */

import { after, describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { argv, env, exit, versions } from 'node:process';
import { fileURLToPath, pathToFileURL } from 'node:url';

import {
	assert_staged_fresh,
	napi_addon_check,
	napi_loader_checks,
	napi_staged_triple,
	stage_napi_consumer,
	wasm_package_checks,
	wasm_package_dir
} from './check_staged_freshness.ts';
import { register_imports_api_suite } from './imports_suite.ts';
import { literal_values_replacer } from '../benches/js/lib/js_values.ts';
import { register_strip_api_suite } from './strip_suite.ts';
import { register_parse_failure_suite } from './parse_failure_suite.ts';

const PACKAGES = ['format', 'parse', 'all', 'napi'] as const;
type Package = (typeof PACKAGES)[number];

/** The packages that carry the type strip: the umbrella and the native loader. */
const STRIP_PACKAGES: ReadonlySet<Package> = new Set(['all', 'napi']);

/** The packages that carry the import records: the same two. */
const IMPORTS_PACKAGES: ReadonlySet<Package> = new Set(['all', 'napi']);

/** The packages whose root formats, so their parse family is the `./parse` entry's. */
const PARSE_SUBPATH_PACKAGES: ReadonlySet<Package> = new Set(['all', 'napi']);

/** The tape route's probe sources: a BOM (counted for TypeScript, elided for Svelte and CSS),
 * astral and non-ASCII text, a template, a comment and numbers, per language. */
const TAPE_ROUTE_SOURCES = [
	['typescript', '\ufeffconst é = `x${1}😀`; /* c */ let a = [1, 2.5, -0, 1_0n, /é(x)/gu];'],
	['svelte', '\ufeff<div title="é" {...a}>{b}😀</div><style>a { color: red }</style>'],
	['css', '\ufeff@media (min-width: 1px) { a::before { content: "é" } }']
] as const;

/**
 * The tape route under Bun: `parse_<lang>` decodes the engine's tape — over the native addon a
 * view of the loader's reused tape buffer the addon writes into, over WASM a view of the instance's
 * memory — into the tree the same package's `parse_<lang>` returns under Node, key order
 * included: `entry` is imported by a `node` child, which prints each tree's `JSON.stringify` —
 * a regex or BigInt literal's value (acorn's `RegExp` / `bigint`) spelled as its literal by
 * `literal_values_replacer`, so both runtimes' values are compared.
 */
/** The module both sides take `literal_values_replacer` from, the `node` child by URL. */
const JS_VALUES_URL = new URL('../benches/js/lib/js_values.ts', import.meta.url).href;

function register_tape_route_suite(label: string, api: Record<string, any>, entry: string): void {
	describe(`tape route: ${label}`, () => {
		it('parse_<lang> is the tree Node decodes', () => {
			const script =
				`const api = await import(${JSON.stringify(pathToFileURL(entry).href)});\n` +
				`const sources = ${JSON.stringify(TAPE_ROUTE_SOURCES)};\n` +
				`const { literal_values_replacer } = await import(${JSON.stringify(JS_VALUES_URL)});\n` +
				'process.stdout.write(JSON.stringify(sources.map(([l, s]) => ' +
				'JSON.stringify(api[`parse_${l}`](s).ast, literal_values_replacer))));\n';
			const node = spawnSync('node', ['--input-type=module', '-e', script], {
				encoding: 'utf8',
				env
			});
			assert.equal(node.status, 0, `node: ${node.error ?? node.stderr}`);
			const under_node: Array<string> = JSON.parse(node.stdout);
			TAPE_ROUTE_SOURCES.forEach(([language, source], i) => {
				for (let n = 0; n < 3; n++) {
					const tape = api[`parse_${language}`](source);
					assert.equal(tape.ok, true, language);
					assert.equal(JSON.stringify(tape.ast, literal_values_replacer), under_node[i], language);
				}
			});
		});
	});
}

/** The launcher flag that turns a missing `bun` from a warn-skip into a failure. */
const REQUIRE_FLAG = '--require-bun';

/** The env var the launcher hands the suite its package list in. */
const PACKAGES_ENV = 'TSV_BUN_PACKAGES';

const ROOT = fileURLToPath(new URL('..', import.meta.url));

if (versions.bun === undefined) {
	launch(argv.slice(2));
} else {
	await register(env[PACKAGES_ENV]?.split(',') ?? []);
}

/** The launcher: validate the package names, then run this file under `bun test`. */
function launch(args: Array<string>): void {
	const require_bun = args.includes(REQUIRE_FLAG);
	const names = [...new Set(args.filter((arg) => arg !== REQUIRE_FLAG))];
	const unknown = names.filter((arg) => !(PACKAGES as ReadonlyArray<string>).includes(arg));
	if (unknown.length > 0) {
		console.error(
			`unknown argument: ${unknown.join(', ')} (expected ${REQUIRE_FLAG} and packages from ${PACKAGES.join(' / ')})`
		);
		exit(1);
	}
	const packages = names.length > 0 ? names : PACKAGES;
	const result = spawnSync('bun', ['test', fileURLToPath(import.meta.url)], {
		stdio: 'inherit',
		env: { ...env, [PACKAGES_ENV]: packages.join(',') }
	});
	if ((result.error as { code?: string } | undefined)?.code === 'ENOENT') {
		const what = `the parse-failure table under Bun over ${packages.join(', ')}`;
		if (require_bun) {
			console.error(`✗ bun not found — ${what} is required here (${REQUIRE_FLAG}); install bun`);
			exit(1);
		}
		console.warn(
			`⚠ bun not found — SKIPPED ${what}; ` +
				"neither engine's returned failure is graded under Bun on this machine"
		);
		exit(0);
	}
	if (result.error) throw result.error;
	if (result.status === null) {
		console.error(`✗ bun test died by signal ${result.signal}`);
		exit(1);
	}
	exit(result.status);
}

/** The suite: stage each named package into a temp consumer and register the table over it. */
async function register(packages: Array<string>): Promise<void> {
	if (
		packages.length === 0 ||
		packages.some((p) => !(PACKAGES as ReadonlyArray<string>).includes(p))
	) {
		console.error(
			`${PACKAGES_ENV} must name packages from ${PACKAGES.join(' / ')} — run through the launcher: npm run test:bun`
		);
		exit(1);
	}
	const named = packages as Array<Package>;
	const triple = named.includes('napi') ? napi_staged_triple() : '';
	await assert_staged_fresh(
		named.flatMap((p) =>
			p === 'napi' ? [napi_addon_check(triple), ...napi_loader_checks()] : wasm_package_checks(p)
		)
	);

	const consumer = mkdtempSync(join(tmpdir(), 'tsv_bun_'));
	after(() => {
		// best-effort: a leaked temp staging is harmless, and a failed cleanup must not fail
		// an otherwise-green run
		try {
			rmSync(consumer, { recursive: true, force: true });
		} catch {
			// leaked
		}
	});
	const scope = join(consumer, 'node_modules', '@fuzdev');
	mkdirSync(scope, { recursive: true });

	// every import ahead of the first `describe`: a top-level await after one yields to a
	// runner that may already be draining what is registered
	const apis: Array<[string, Record<string, unknown>, Package, string]> = [];
	for (const p of named) {
		let name: string;
		if (p === 'napi') {
			name = '@fuzdev/tsv';
			stage_napi_consumer(consumer, triple);
		} else {
			// a link: the wasm packages import nothing but their own relative files
			const dir = join(ROOT, wasm_package_dir(p));
			name = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8')).name;
			symlinkSync(dir, join(consumer, 'node_modules', name), 'junction');
		}
		// the bare specifiers, resolved from inside the consumer as its own import would be: the
		// root, and the `./parse` entry where the root formats (the parse-only root carries the
		// family itself)
		const entry = join(consumer, `${p}.mjs`);
		writeFileSync(
			entry,
			`export * from ${JSON.stringify(name)};\n` +
				(PARSE_SUBPATH_PACKAGES.has(p) ? `export * from ${JSON.stringify(`${name}/parse`)};\n` : '')
		);
		apis.push([name, await import(pathToFileURL(entry).href), p, entry]);
	}
	for (const [name, api, p, entry] of apis) {
		register_parse_failure_suite(`${name} under Bun`, api);
		if (p !== 'format') register_tape_route_suite(`${name} under Bun`, api, entry);
		// the strip's refusal is an engine-built object too, returned through the same path
		if (STRIP_PACKAGES.has(p)) register_strip_api_suite(`${name} under Bun`, api);
		if (IMPORTS_PACKAGES.has(p)) register_imports_api_suite(`${name} under Bun`, api);
	}
}
