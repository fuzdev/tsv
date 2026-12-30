/**
 * Node.js tests for the staged N-API npm packages — the `@fuzdev/tsv`
 * loader over a real platform package, consumed the way npm lays them out.
 *
 * `scripts/test_napi.ts` covers the raw addon boundary; this covers the
 * PACKAGE surface a consumer installs: the loader's platform resolution, that
 * both an ESM and a CommonJS host can load it (the loader is ESM, like the
 * wasm packages; the platform `.node` rides a `createRequire` shim), the
 * wasm-parity `(source, options?)` bags with their
 * exact error strings, the package.json
 * selection fields, the unsupported-platform error, the refusal of a platform
 * package from another release, and the `tsv` bin —
 * `bin.cjs`, the dispatcher that execs the platform package's native
 * `tsv_cli` binary: that it really dispatches (Rust's own read-error wording), that it
 * forwards exit codes, stdio, and stdin, that `--version` matches the staged
 * package version (binary↔package lockstep), that `npm pack` would ship the
 * binary (executable, where a mode exists), that a child's signal death is
 * re-raised, and that with the binary removed or unrunnable it degrades to the
 * shared `cli.js` JS mirror over the native engine. Because both CLIs are
 * present here and only here, this is also where their FLAG SETS are held
 * together — the mirror's are hand-written and would otherwise drift. The
 * discovery-parity scenario table runs through BOTH bin entries — the
 * dispatcher (native discovery through the shim, the real `npx tsv` path)
 * and cli.js directly (the fallback JS loop over the native `IgnoreStack`),
 * mirroring `scripts/test_npm.ts`'s CLI coverage over the wasm copy.
 *
 * Stages `crates/tsv_napi/pkg/{napi,<triple>}` into a temp `node_modules`
 * (the loader's `require('@fuzdev/tsv-<triple>')` resolves upward from
 * its own location, so a copy inside a temp node_modules resolves its sibling
 * there). A second staging WITHOUT the platform package asserts the
 * unsupported-platform error path; a third with the platform package but the
 * CLI binary removed asserts the dispatcher's JS fallback; two further
 * POSIX-only stagings assert the degraded binary paths (non-executable →
 * warn + JS fallback, signal death → re-raise).
 *
 * Usage: node --test scripts/test_napi_npm.ts   (or `npm run test:napi:npm`)
 * Prerequisite: npm run build:napi:packages
 */

import { after, describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { Buffer } from 'node:buffer';
import { spawnSync } from 'node:child_process';
import {
	chmodSync,
	existsSync,
	mkdirSync,
	mkdtempSync,
	readFileSync,
	rmSync,
	statSync,
	writeFileSync
} from 'node:fs';
import { createRequire } from 'node:module';
import { constants as os_constants, tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { CORE_CRATES } from '../benches/js/lib/crate_lists.ts';
import { json_wire_replacer } from '../benches/js/lib/js_values.ts';
import {
	assert_staged_fresh,
	NAPI_LOADER_DIR,
	NAPI_PKG_ROOT,
	NAPI_STAGING_SOURCES,
	napi_addon_check,
	napi_loader_checks,
	napi_staged_triple,
	stage_napi_consumer,
	staged_staleness,
	type StagedStaleness,
	wasm_package_checks,
	wasm_package_dir
} from './check_staged_freshness.ts';
import { LOADER_VERSION_FILE, loader_version_module } from './build_napi_packages.ts';
import { cli_binary_name } from './napi_host.ts';
import {
	ALL_FAMILIES,
	FACADE_SOURCE_DIR,
	type FacadeDeclarations,
	facade_files,
	facade_type_names
} from './npm_facade.ts';
import { npm_pack_reports, THIRD_PARTY_NOTICE } from './npm_metadata.ts';
import { register_discovery_parity_suite } from './discovery_parity_suite.ts';
import { register_dts_specifier_test } from './dts_specifiers.ts';
import { assert_dialect_axis, register_facade_surface_suite } from './facade_surface_suite.ts';
import { loc_key_order } from './loc_key_order.ts';
import {
	register_strip_api_suite,
	register_strip_cli_suite,
	STRIP_CLI_ROWS,
	STRIP_OK_ROWS,
	STRIP_PARSE_ERROR_ROWS,
	STRIP_REFUSAL_ROWS,
	type StripRowOptions
} from './strip_suite.ts';
import {
	IMPORTS_PARSE_ERROR_ROWS,
	imports_fixtures,
	register_imports_api_suite
} from './imports_suite.ts';
import {
	LONE_CR_REFUSAL,
	LONE_CR_TAG_COMMENT,
	ok_ast,
	ok_code,
	parse_failures,
	register_parse_failure_suite
} from './parse_failure_suite.ts';

const pkg_root = NAPI_PKG_ROOT;
// The staged dir name is the BUILD script's triple detection (Deno-side);
// the loader detects with Node's own APIs. The import below succeeds only
// when the two agree, so host-triple agreement is gated here for free.
const triple = napi_staged_triple();

/** Stage the loader (+ optionally the platform package) into a fresh temp node_modules. */
const stage = (with_platform: boolean): string => {
	const tmp = mkdtempSync(join(tmpdir(), 'tsv_napi_npm_'));
	stage_napi_consumer(tmp, with_platform ? triple : null);
	return tmp;
};

const cli_binary = cli_binary_name(triple);

// A stale staging silently green-tests OLD code: this suite once sat over a
// pre-fix `tsv_cli` binary in crates/tsv_napi/pkg (it still panicked on
// `--jobs 100000`) and `test:napi:npm:run` would have tested it without a
// word. Staged mtimes are compared directly against the SOURCES, which
// catches both lags at once — a `target/` build behind the sources, and a
// staged copy behind the build. `npm run test:napi:npm` (build-first)
// passes this for free; BENCH_STALE_OK=1 is the deliberate-stale override.
await assert_staged_fresh([
	// the discovery crates it names are what the parity rows over `IgnoreStack` would
	// otherwise grade stale and green
	napi_addon_check(triple),
	{
		// the incident artifact: the real tsv_cli binary shipped beside the addon
		label: 'staged native CLI binary',
		staged: `${pkg_root}/${triple}/${cli_binary}`,
		crates: [...CORE_CRATES, 'tsv_cli', 'tsv_ignore', 'tsv_discover'],
		files: NAPI_STAGING_SOURCES,
		rebuild: 'npm run build:napi:packages'
	},
	...napi_loader_checks()
]);

// The one artifact this suite READS but does not build: `@fuzdev/tsv-wasm`,
// which the export-set parity claim below compares the loader against. Absent
// or STALE it is skipped, not failed — `npm run test:napi:npm` cannot
// refresh another package's staging, and the two cases are equally unusable
// here, since an export set captured before the delta moved reads as clean.
// Graded by the one list every reader of that staging shares
// (`wasm_package_checks`), because a feature or an export moves with any of them.
const wasm_package_index = `${wasm_package_dir('all')}/index.js`;
/** The wasm umbrella's `./parse` entry under Node, beside its root. */
const wasm_package_parse = `${wasm_package_dir('all')}/parse.js`;
/** The wasm umbrella's two Node entries, the root and `./parse`, as one table — the loader's
 * `api` counterpart. */
const import_wasm_entries = async (): Promise<Record<string, any>> => ({
	...(await import(pathToFileURL(wasm_package_index).href)),
	...(await import(pathToFileURL(wasm_package_parse).href))
});
let wasm_parity_staleness: StagedStaleness | undefined;
for (const check of wasm_package_checks('all')) {
	wasm_parity_staleness = await staged_staleness(check);
	if (wasm_parity_staleness) break;
}
const wasm_parity_skip: string | false = wasm_parity_staleness
	? `${wasm_parity_staleness.reason} — restage: npm run build:npm:all`
	: false;

const staged = stage(true);
const staged_bare = stage(false);
// The dispatcher-fallback staging: platform package present, CLI binary
// removed — bin.cjs must degrade to the cli.js JS mirror over the native engine.
const staged_no_binary = stage(true);
rmSync(join(staged_no_binary, 'node_modules', '@fuzdev', `tsv-${triple}`, cli_binary));
// The mismatched-pair staging: the loader stamped with a version the platform addon was not
// built at, which `addon.js` must refuse at load. The addon's version is compiled in, so the
// loader's side is the one a test can move without a second build — the comparison is the
// same either way round.
const MISMATCHED_VERSION = '0.0.0-mismatch';
const staged_mismatch = stage(true);
writeFileSync(
	join(staged_mismatch, 'node_modules', '@fuzdev', 'tsv', LOADER_VERSION_FILE),
	loader_version_module(MISMATCHED_VERSION)
);

// Degraded-binary stagings, posix-only: Windows has no execute bit, and the
// signal fake is a shell script.
const posix = process.platform !== 'win32';
let staged_bad_mode = '';
let staged_signal = '';
let staged_signal_usr1 = '';
let staged_pid = '';
if (posix) {
	// binary present but not executable — the spawn-EACCES fallback path
	staged_bad_mode = stage(true);
	chmodSync(join(staged_bad_mode, 'node_modules', '@fuzdev', `tsv-${triple}`, cli_binary), 0o644);
	// "binary" that kills itself — the signal re-raise path
	staged_signal = stage(true);
	writeFileSync(
		join(staged_signal, 'node_modules', '@fuzdev', `tsv-${triple}`, cli_binary),
		'#!/bin/sh\nkill -TERM $$\n',
		{ mode: 0o755 }
	);
	// "binary" that dies by SIGUSR1 — whose re-raise would start Node's inspector
	// rather than end the dispatcher, so it is reported instead
	staged_signal_usr1 = stage(true);
	writeFileSync(
		join(staged_signal_usr1, 'node_modules', '@fuzdev', `tsv-${triple}`, cli_binary),
		'#!/bin/sh\nkill -USR1 $$\n',
		{ mode: 0o755 }
	);
	// "binary" that names the process it runs in — the dispatcher's own where it execs
	staged_pid = stage(true);
	writeFileSync(
		join(staged_pid, 'node_modules', '@fuzdev', `tsv-${triple}`, cli_binary),
		'#!/bin/sh\necho $$\n',
		{ mode: 0o755 }
	);
}

/** The empty tree the `--jobs` verdict table lists (see that suite for why an
 * empty one). Staged here, beside the other temp dirs, so the file's ONE
 * `after` owns every cleanup: a hook registered inside a `describe` does not
 * run when a `--test-name-pattern` filters that suite out, while the body that
 * made the directory runs regardless — so iterating on one test would leak a
 * staging per run. */
const empty_dir = mkdtempSync(join(tmpdir(), 'tsv_jobs_'));

/** One already-formatted file for the `--jobs` parity rows, which need a run that
 * SUCCEEDS on an accepted width: `--list` refuses `--jobs` outright (both bins), and a
 * `--check` over an empty scope is the nothing-in-scope error. Module scope and cleaned
 * up by the file's one `after`, like `empty_dir`. */
const jobs_dir = mkdtempSync(join(tmpdir(), 'tsv_jobs_check_'));
writeFileSync(join(jobs_dir, 'a.ts'), 'const x = 1;\n');

/** Scratch tree for the invalid-UTF-8 parity rows, which need real files on
 * disk to prove neither bin rewrote one. Module scope for the same reason as
 * `empty_dir` — the file's one `after` owns the cleanup. */
const utf8_dir = mkdtempSync(join(tmpdir(), 'tsv_utf8_'));

after(() => {
	// Best-effort: on Windows the loaded addon stays mapped into the process,
	// so its .node file — and therefore `staged` — is undeletable until exit
	// (EPERM). A leaked temp staging is harmless (ephemeral CI runners, OS
	// temp); a cleanup failure must not fail an otherwise-green suite. The
	// bare staging loads nothing and deletes everywhere.
	for (const dir of [
		staged,
		staged_bare,
		staged_no_binary,
		staged_mismatch,
		staged_bad_mode,
		staged_signal,
		staged_signal_usr1,
		staged_pid,
		empty_dir,
		jobs_dir,
		utf8_dir
	]) {
		if (!dir) continue;
		try {
			rmSync(dir, { recursive: true, force: true });
		} catch {
			// leaked — see above
		}
	}
});

const loader_path = join(staged, 'node_modules', '@fuzdev', 'tsv', 'index.js');
const loader_parse_path = join(staged, 'node_modules', '@fuzdev', 'tsv', 'parse.js');
// ESM import of the ESM loader — the ordinary consumer path: the root, and the `./parse`
// entry (the parse family), which share one addon.
const root_api = await import(pathToFileURL(loader_path).href);
const parse_api = await import(pathToFileURL(loader_parse_path).href);
/** Both entries' exports as one table, for the rows that read a family by its name. */
const api: Record<string, any> = { ...root_api, ...parse_api };
/**
 * The libc detection, loaded here rather than in its own suite far below.
 * Two reasons, and the second is a trap:
 *
 * - A `let` filled in by the suite's first test makes every later row depend
 *   on that one having run, so a `--test-name-pattern` selecting a single row
 *   reports `is_musl is not a function` instead of the verdict it is about.
 * - ⚠️ NO TOP-LEVEL `await` MAY FOLLOW THE FIRST `describe` IN THIS FILE. Each
 *   one yields, and node:test drains whatever is already registered while it
 *   does — including the root `after`, which deletes `staged`. Registration
 *   below then races a teardown that already ran, and the suites past the
 *   await fail with `Cannot find module .../@fuzdev/tsv/cli.js`. A full run
 *   usually wins the race (the registered suites outlast the await) and a
 *   filtered one loses it, which is the worst shape a trap can have. Every
 *   top-level await in this file therefore sits above the first `describe`.
 */
const { is_musl, platform_triple } = (await import(
	pathToFileURL(join(staged, 'node_modules', '@fuzdev', 'tsv', 'platform.cjs')).href
)) as {
	is_musl: (probes?: unknown) => boolean;
	platform_triple: () => string;
};

/** Assert `fn` throws an Error whose message contains `needle` exactly. */
const throws_with = (fn: () => unknown, needle: string): void => {
	assert.throws(fn, (e: unknown) => {
		assert.ok(e instanceof Error, `expected an Error, got ${typeof e}`);
		assert.ok(
			e.message.includes(needle),
			`error message missing ${JSON.stringify(needle)}: ${e.message}`
		);
		return true;
	});
};

describe('@fuzdev/tsv loader (staged npm shape)', () => {
	it('formats every language', () => {
		assert.equal(ok_code(api.format_typescript('const   x=1')), 'const x = 1;\n');
		assert.equal(ok_code(api.format_css('a{color:red}')), 'a {\n\tcolor: red;\n}\n');
		assert.equal(ok_code(api.format_svelte('<div   >x</div   >')), '<div>x</div>\n');
	});

	// The four WASM lifecycle exports are deliberately ABSENT, and the absence is API:
	// cli.js reads a missing `wasm_module` as "bind workers to this loader" and
	// a missing `reinstantiate` as "a trapped engine cannot be recovered" — an
	// accidental export here would silently flip those branches.
	it('exports none of the four WASM lifecycle exports', () => {
		for (const entry of [root_api, parse_api]) {
			assert.strictEqual(entry.wasm_module, undefined);
			assert.strictEqual(entry.reinstantiate, undefined);
			assert.strictEqual(entry.init, undefined);
			assert.strictEqual(entry.init_sync, undefined);
		}
	});

	// The split: the root formats, strips, collects import records and matches ignore files;
	// the parse family, the AST helpers and the tape decoder are the `./parse` entry's alone.
	it('the root carries no parse family; ./parse carries nothing else', () => {
		assert.deepEqual(Object.keys(root_api).sort(), [
			'IgnoreStack',
			'format_css',
			'format_svelte',
			'format_typescript',
			'parse_imports_svelte',
			'parse_imports_typescript',
			'strip_typescript'
		]);
		assert.deepEqual(Object.keys(parse_api).sort(), [
			'create_locator',
			'parse_css',
			'parse_svelte',
			'parse_typescript',
			'reconstruct_locations'
		]);
		// what the root imports (its module doc names the parse entry, so its code is read)
		const root_imports = [
			...readFileSync(loader_path, 'utf8').matchAll(/^(?:import|export) .* from '([^']+)';$/gm)
		].map((m) => m[1]);
		assert.deepEqual(root_imports.sort(), [
			'./addon.js',
			'./api.js',
			'./api_imports.js',
			'./api_strip.js'
		]);
		assert.match(readFileSync(loader_parse_path, 'utf8'), /from '\.\/tape_engine\.js'/);
	});

	// The class carries the same kind of delta one level down: a GC-managed
	// native object has no hand to free, so `free()` and the `[Symbol.dispose]`
	// wasm-bindgen aliases to it are absent here. Stated as its own claim
	// because the README lists it beside the four above, and a reader who takes
	// "export for export" literally would otherwise expect `free()` to exist.
	it('its IgnoreStack carries no manual-lifetime methods', () => {
		const proto = api.IgnoreStack.prototype;
		assert.strictEqual(proto.free, undefined);
		assert.strictEqual(proto[Symbol.dispose], undefined);
		assert.strictEqual(typeof proto.classify_dir, 'function');
	});

	// The parity claim itself, as a SET rather than as prose maintained in two
	// places (`npm/index.js`'s module doc and the README both list the delta).
	// SKIPPED, not failed, when the wasm package is absent or stale: this task
	// does not build that package, so grading it either way would be answering
	// about code the run cannot refresh — and a stale staging is exactly as
	// unusable here as a missing one, since an export set from before the delta
	// moved reads as clean. So it gates wherever both are current: after
	// `build:packages` locally, and in the CI job that builds every publishable
	// bundle. The verdict is `wasm_parity_skip`, graded at module scope because
	// reading mtimes is async and a `describe` body must register its tests
	// synchronously.
	it(
		'differs from @fuzdev/tsv-wasm by exactly the WASM lifecycle',
		{ skip: wasm_parity_skip },
		async () => {
			// entry by entry: the root, then `./parse`
			const wasm = await import(pathToFileURL(wasm_package_index).href);
			const wasm_parse = await import(pathToFileURL(wasm_package_parse).href);
			for (const [label, wasm_entry, native_entry, lifecycle] of [
				['the root', wasm, root_api, ['init', 'init_sync', 'reinstantiate', 'wasm_module']],
				// the wasm `./parse` re-exports its root's lifecycle, less `wasm_module` (the Node
				// root's alone), so the native `./parse` is short those three
				['./parse', wasm_parse, parse_api, ['init', 'init_sync', 'reinstantiate']]
			] as const) {
				assert.deepEqual(
					Object.keys(wasm_entry)
						.filter((name) => !(name in native_entry))
						.sort(),
					lifecycle,
					`the wasm package's ${label} has an export this loader's is missing`
				);
				assert.deepEqual(
					Object.keys(native_entry)
						.filter((name) => !(name in wasm_entry))
						.sort(),
					[],
					`this loader's ${label} has an export the wasm package's is missing`
				);
			}
			// And one level down, over the shared class. `Reflect.ownKeys`, not
			// `getOwnPropertyNames`: half the stated delta is `[Symbol.dispose]`,
			// which the glue assigns as an own SYMBOL-keyed property after the
			// class body, and a name-only walk cannot see it — so the prose would
			// have gone on claiming a delta the set diff never graded.
			const own_keys = (proto: object): Array<string> => Reflect.ownKeys(proto).map(String);
			const wasm_methods = own_keys(wasm.IgnoreStack.prototype);
			const native_methods = own_keys(api.IgnoreStack.prototype);
			assert.deepEqual(
				wasm_methods.filter((name) => !native_methods.includes(name)).sort(),
				['Symbol(Symbol.dispose)', '__destroy_into_raw', 'free'],
				'the wasm IgnoreStack has a method this one is missing beyond its manual lifetime'
			);
			assert.deepEqual(
				native_methods.filter((name) => !wasm_methods.includes(name)).sort(),
				[],
				'the native IgnoreStack has a method the wasm one is missing'
			);
			// And the subpaths: the wasm package's `./worker` is its WASM lifecycle too (the
			// lazy entry a worker initializes from a handed module); every other subpath —
			// `./locations` included — both packages export.
			const subpaths = (dir: string): Array<string> =>
				Object.keys(JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8')).exports);
			const wasm_subpaths = subpaths(dirname(wasm_package_index));
			const native_subpaths = subpaths(join(staged, 'node_modules', '@fuzdev', 'tsv'));
			assert.deepEqual(
				wasm_subpaths.filter((name) => !native_subpaths.includes(name)).sort(),
				['./worker'],
				'the wasm package exports a subpath this loader is missing'
			);
			assert.deepEqual(
				native_subpaths.filter((name) => !wasm_subpaths.includes(name)).sort(),
				[],
				'this loader exports a subpath the wasm package is missing'
			);
		}
	);

	// One input, one error: the kind, the message, the frame, the span and the `loc`, from
	// both engines alike — each engine builds the published error itself, so this is what
	// holds the two builders to one object. Gated on the wasm package being current, as the
	// export parity above is.
	it(
		'returns the same parse failures as @fuzdev/tsv-wasm',
		{ skip: wasm_parity_skip },
		async () => {
			const wasm = await import_wasm_entries();
			assert.deepEqual(parse_failures(api), parse_failures(wasm));
		}
	);

	// The tape route under `parse_<lang>`: the raw export hands the words over as a typed array
	// copied into a buffer V8 owns (4-aligned by type), its exact bytes the header's length, and
	// the facade's decode, stringified with its regex and BigInt literal values spelled as the
	// wire spells them (`json_wire_replacer`), is the native CLI's span-only wire byte for byte.
	it('the raw tape export returns aligned words the facade decodes to the native wire', () => {
		const addon = createRequire(loader_path)(`@fuzdev/tsv-${platform_triple()}`);
		for (const [language, source] of [
			['typescript', '\ufeffconst é = `x${1}😀`, r = /é/u, b = 1_0n;'],
			['svelte', '\ufeff<div title="é">{a}😀</div><style>a { color: red }</style>'],
			['css', '\ufeffa::before { content: "é" }']
		] as const) {
			const words = addon[`parse_tape_${language}`](source);
			assert.ok(words instanceof Uint32Array, language);
			assert.equal(words.byteOffset % 4, 0, language);
			assert.equal(words[0], 0x54565354, `${language}: the magic`);
			assert.ok(32 + words[3]! * 4 + words[4]! <= words.byteLength, language);
			const native = run_native(['parse', '--content', source, '--parser', language]);
			assert.equal(native.status, 0, native.stderr);
			assert.equal(
				`${JSON.stringify(ok_ast(api[`parse_${language}`](source)), json_wire_replacer)}\n`,
				native.stdout,
				language
			);
		}
		// a failure is the returned failure object, not a tape — the one the facade hands back
		assert.deepEqual(addon.parse_tape_typescript('const = ;'), api.parse_typescript('const = ;'));
	});

	// The bench-only `parse_internal_<lang>` is `tsv_napi`'s `bench` feature, which no shipped
	// build passes: the platform package's addon does not carry it.
	it('the addon compiles no bench-only parse_internal_*', () => {
		const addon = createRequire(loader_path)(`@fuzdev/tsv-${platform_triple()}`);
		assert.deepEqual(
			Object.keys(addon).filter((name) => name.startsWith('parse_internal_')),
			[]
		);
	});

	// The tape is a buffer V8 owns, which its GC reclaims like any other, not an external one
	// whose napi finalizer waits for the event loop to turn: a synchronous loop over many files
	// would otherwise hold every tape it made until it yields. Node's `arrayBuffers` counts only
	// the buffers V8 allocated.
	it('the raw tape export hands over a buffer V8 owns', () => {
		const addon = createRequire(loader_path)(`@fuzdev/tsv-${platform_triple()}`);
		const source = 'const x = { a: [1, 2, 3], b: "str" };\n'.repeat(200);
		const before = process.memoryUsage().arrayBuffers;
		const words = addon.parse_tape_typescript(source);
		assert.ok(words instanceof Uint32Array);
		assert.ok(process.memoryUsage().arrayBuffers - before >= words.byteLength);
	});

	// The loader hands the addon one buffer to write every tape into, so a tape is a view of
	// it valid only until the next call: every result must already be decoded off it. A
	// result made before a later call - smaller, larger, a failure, another language - must
	// read as it did when it was made.
	it('a parse result stays valid after the next call reuses the tape buffer', () => {
		const sources = [
			'const a = { k: [1, 2, 3], s: "x" };\n'.repeat(3000),
			'let b = 2;',
			'function c(x: number): string { return `${x}`; }\n'.repeat(5000),
			'const = ;',
			'type D = { e: string };'
		];
		const first = sources.map((source) => api.parse_typescript(source));
		const snapshot = JSON.stringify(first, json_wire_replacer);
		const svelte = ok_ast(api.parse_svelte('<div class="x">{y}</div>'));
		const svelte_snapshot = JSON.stringify(svelte);
		const located = [
			ok_ast(api.parse_typescript('const a = 1;\nlet b = [a];\n', { locations: true })),
			ok_ast(api.parse_svelte('<p>\n{x}</p>\n', { locations: true }))
		];
		const located_snapshot = JSON.stringify(located);
		for (const source of [...sources].reverse()) api.parse_typescript(source);
		api.parse_css('a { color: red }');
		assert.equal(JSON.stringify(first, json_wire_replacer), snapshot);
		assert.equal(JSON.stringify(svelte), svelte_snapshot);
		assert.equal(JSON.stringify(located), located_snapshot);
		// and each still equals a parse made afresh
		assert.equal(
			JSON.stringify(
				sources.map((source) => api.parse_typescript(source)),
				json_wire_replacer
			),
			snapshot
		);
	});

	// The raw export with a buffer: a tape that fits is written into it, its word count
	// returned; one that does not is the fresh `Uint32Array`, the buffer left untouched.
	it('the raw tape export writes into a buffer that holds the tape', () => {
		const addon = createRequire(loader_path)(`@fuzdev/tsv-${platform_triple()}`);
		const source = 'const x = { a: [1, 2, 3], b: "str" };\n'.repeat(200);
		const fresh = addon.parse_tape_typescript(source);
		assert.ok(fresh instanceof Uint32Array);
		const into = Buffer.alloc(fresh.byteLength + 64, 0xab);
		const count = addon.parse_tape_typescript(source, undefined, undefined, into);
		assert.equal(count, fresh.length);
		assert.deepEqual(new Uint32Array(into.buffer, into.byteOffset, count), fresh);
		assert.ok(into.subarray(fresh.byteLength).every((byte) => byte === 0xab));
		// exactly the tape's size fits
		const exact = Buffer.alloc(fresh.byteLength, 0xee);
		assert.equal(addon.parse_tape_typescript(source, undefined, undefined, exact), fresh.length);
		assert.deepEqual(new Uint32Array(exact.buffer, exact.byteOffset, fresh.length), fresh);
		// a buffer at an offset no word aligns to: the write is bytewise
		const backing = Buffer.alloc(fresh.byteLength + 8, 0);
		const unaligned = backing.subarray(1, 1 + fresh.byteLength);
		assert.equal(
			addon.parse_tape_typescript(source, undefined, undefined, unaligned),
			fresh.length
		);
		assert.ok(Buffer.from(fresh.buffer, fresh.byteOffset, fresh.byteLength).equals(unaligned));
		assert.equal(backing[0], 0);
		const small = Buffer.alloc(fresh.byteLength - 4, 0xcd);
		assert.deepEqual(addon.parse_tape_typescript(source, undefined, undefined, small), fresh);
		assert.ok(small.every((byte) => byte === 0xcd));
		assert.deepEqual(
			addon.parse_tape_typescript('const = ;', undefined, undefined, into),
			addon.parse_tape_typescript('const = ;')
		);
	});

	it('parses to span-only objects', () => {
		const ast = ok_ast(api.parse_typescript('const x = 1;'));
		assert.equal(ast.type, 'Program');
		assert.equal(ast.body[0].loc, undefined, 'the default wire is span-only');
		assert.equal(typeof ast.body[0].start, 'number');
		const svelte = ok_ast(api.parse_svelte('<div>x</div>'));
		assert.equal(svelte.type, 'Root');
		assert.equal(svelte.fragment.nodes[0].loc, undefined);
		assert.equal(svelte.fragment.nodes[0].name_loc, undefined);
		const css = ok_ast(api.parse_css('a { color: red }'));
		assert.equal(css.type, 'StyleSheetFile');
		assert.equal(css.children[0].loc, undefined);
	});

	// The facade, the decoder and the helper ship together — the pure-JS `api_parse.js`,
	// `tape_decode.js`, `locations.js` and the `locations_core.js` the last two share are
	// copied in from the wasm packages, so this asserts the copies landed and are WIRED:
	// `{locations: true}` (the decoder's loc mode) deep-equals the helper's reconstruction of
	// the default parse, in all three languages, with `loc` in the loc wire's key order.
	// Whether both equal the native `loc` emitter is `npm run check:tape`'s and
	// `npm run check:loc`'s, over every fixture document; the CLI section below compares
	// `parse --locations` with the native binary's byte for byte.
	it('the locations helpers ship, and {locations: true} matches them', () => {
		const source = 'const x = 1;\nconst y = 2;\n';
		const spans = ok_ast(api.parse_typescript(source));
		assert.equal(spans.body[1].loc, undefined, 'the default wire starts without loc');
		assert.equal(api.reconstruct_locations(source, spans), spans, 'mutates and returns the ast');
		assert.deepEqual(spans, ok_ast(api.parse_typescript(source, { locations: true })));
		// The amortized entry point over the same source, the language named.
		const locator = api.create_locator(source, { language: 'typescript' });
		assert.deepEqual(locator.loc_of(spans.body[1]), spans.body[1].loc);
		assert.deepEqual(locator.position_at(spans.body[1].start), spans.body[1].loc.start);
		// Svelte (LF-only for the whole document, `name_loc` and `character` restored) and
		// CSS through the facade.
		const sv =
			'<script>\nlet a = 1;\u2028let b = 2;\n</script>\n<div /* c */ {x}>\n{#each xs as { a }}{a}{/each}\n</div>\n<style>\np { }\n</style>\n';
		const sv_located = ok_ast(api.parse_svelte(sv, { locations: true }));
		assert.deepEqual(api.reconstruct_locations(sv, ok_ast(api.parse_svelte(sv))), sv_located);
		assert.ok(sv_located.fragment.nodes.some((node: any) => node.name_loc));
		const css = '/* c */\na {\n\tcolor: red;\n}\r\nb { }';
		const css_located = ok_ast(api.parse_css(css, { locations: true }));
		assert.deepEqual(api.reconstruct_locations(css, ok_ast(api.parse_css(css))), css_located);
		assert.ok(css_located.children[0].loc);
		for (const tree of [ok_ast(api.parse_typescript(source, { locations: true })), sv_located]) {
			assert.equal(loc_key_order(tree), null);
		}
		assert.equal(loc_key_order(css_located), null);
	});

	it('the TypeScript sourceType axis reaches parse AND format', () => {
		const script_only = 'var await = 1;\n';
		assert.equal(
			ok_ast(api.parse_typescript(script_only, { sourceType: 'script' })).type,
			'Program'
		);
		assert.equal(api.parse_typescript(script_only, { sourceType: 'module' }).ok, false);
		assert.equal(api.parse_typescript(script_only).ok, false);
		assert.equal(
			ok_code(api.format_typescript('var   await=1', { sourceType: 'script' })),
			'var await = 1;\n'
		);
		// A set source type is exact; an unset one takes the module-then-script
		// fallback, so the same script-only source formats with no bag at all.
		assert.equal(api.format_typescript('var   await=1', { sourceType: 'module' }).ok, false);
		assert.equal(ok_code(api.format_typescript('var   await=1')), 'var await = 1;\n');
		assert.equal(ok_code(api.format_typescript('export const   x=1')), 'export const x = 1;\n');
		// Broken under BOTH grammars: the script retry died at line 1's `import` — a goal
		// gate, which settles the file as a module — so the module's error is the reported
		// one (`with` at line 2).
		assert.match(
			api.format_typescript("import x from 'y';\nwith (a) {\n\tb;\n}\n").error.message,
			/The 'with' statement is not allowed in strict mode/
		);
		throws_with(
			() => api.parse_typescript('const x = 1;', { sourceType: 'sloppy' }),
			"parse option 'sourceType' must be 'script' or 'module' (got 'sloppy')"
		);
	});

	it('the TypeScript dialect axis reaches parse, format AND imports', () => {
		assert_dialect_axis(api);
	});

	// The bag's full refusal set is graded word for word over a fake engine
	// (`scripts/npm_api_test.ts`, gated in `check`); the loader ships that facade verbatim
	// (next test). What is left to prove here is that the loader routes through it: one
	// refusal per export family, the forwarding idiom over the real engine, and the
	// non-string refusal the engines would otherwise each spell their own way.
	it('the loader routes through the shared facade', () => {
		throws_with(
			() => api.parse_typescript('const x = 1;', { locatons: false }),
			"unknown parse option 'locatons' (expected 'locations', 'sourceType' or 'dialect')"
		);
		// every argument refusal is a TypeError, the class `read_source` throws too
		assert.throws(() => api.format_typescript('x', { sourceType: 'sloppy' }), TypeError);
		throws_with(
			() => api.format_css('a{}', { sourceType: 'script' }),
			"format option 'sourceType' is only supported for TypeScript"
		);
		assert.equal(ok_ast(api.parse_svelte('<div>x</div>', { sourceType: undefined })).type, 'Root');
		throws_with(() => api.format_css(42), 'format source must be a string (got number)');
	});

	// export names and the lone-surrogate refusal, shared with the wasm entries' suite
	register_facade_surface_suite('@fuzdev/tsv loader (root)', root_api, { facade_exports: 6 });
	register_facade_surface_suite('@fuzdev/tsv loader (./parse)', parse_api, { facade_exports: 3 });

	it('the loader ships the shared facade verbatim', () => {
		for (const { published, source } of facade_files(ALL_FAMILIES)) {
			assert.equal(
				readFileSync(join(NAPI_LOADER_DIR, published), 'utf8'),
				readFileSync(source, 'utf8'),
				published
			);
		}
	});

	// The loader's `index.d.ts` is hand-written, where the wasm entries' re-export lists are
	// generated from the facade's declarations (`facade_type_names`) — so it is held to
	// that same derived set: every option and error type the facade declares, by name, from
	// the file that declares it.
	it("index.d.ts and parse.d.ts re-export exactly the facade's declared types", () => {
		const reexported = (entry: string, from: string): Array<string> =>
			[
				...readFileSync(join(NAPI_LOADER_DIR, entry), 'utf8').matchAll(
					/^export type \{([^}]*)\} from '([^']+)';/gm
				)
			]
				.filter((m) => m[2] === from)
				.flatMap((m) => m[1]!.split(',').map((name) => name.trim()))
				.filter((name) => name !== '')
				.sort();
		const declared = (file: FacadeDeclarations): Array<string> =>
			facade_type_names(
				file,
				readFileSync(new URL(`../${FACADE_SOURCE_DIR}/${file}`, import.meta.url), 'utf8')
			).sort();
		// the root: format, strip, imports and the error types — no parse type
		assert.deepEqual(
			reexported('index.d.ts', './facade_format.js'),
			declared('facade_format.d.ts')
		);
		assert.deepEqual(reexported('index.d.ts', './facade_parse.js'), []);
		assert.deepEqual(reexported('index.d.ts', './facade_strip.js'), declared('facade_strip.d.ts'));
		assert.deepEqual(
			reexported('index.d.ts', './facade_imports.js'),
			declared('facade_imports.d.ts')
		);
		assert.deepEqual(reexported('index.d.ts', './facade_error.js'), declared('facade_error.d.ts'));
		// `./parse`: the parse types and the error types its results carry
		assert.deepEqual(reexported('parse.d.ts', './facade_parse.js'), declared('facade_parse.d.ts'));
		assert.deepEqual(reexported('parse.d.ts', './facade_error.js'), declared('facade_error.d.ts'));
		assert.deepEqual(reexported('parse.d.ts', './facade_format.js'), []);
	});

	// The discovery matcher rides the package as a class. The `undefined`
	// assertions are the load-bearing ones: napi-rs maps `None` to `null` by
	// default, so the binding spells these `Either<String, Undefined>` to match
	// what wasm-bindgen hands a caller. A regression here is silent under
	// truthiness checks and only bites a consumer testing `=== undefined`.
	it('IgnoreStack mirrors the wasm discovery surface', () => {
		const stack = new api.IgnoreStack();
		assert.equal(stack.is_ignored('dist', true), false);
		stack.push_gitignore('', 'dist/\n');
		assert.equal(stack.is_ignored('dist', true), true);
		assert.equal(stack.is_ignored('src/a.ts', false), false);
		assert.equal(stack.classify_dir('node_modules', false), 'prune');
		assert.equal(stack.classify_dir('src', false), 'descend');
		assert.equal(stack.should_format_file('src/a.ts'), true);
		assert.equal(stack.should_format_file('src/a.txt'), false);
		assert.equal(stack.is_path_pruned('node_modules/x.ts'), true);
		// `dist` is pruned by the `.gitignore` rule with no re-include written under it:
		// nothing to say
		assert.strictEqual(stack.path_shadow_warning('dist/x.ts'), undefined);
		// loose, with a re-include written under the heuristic-pruned `dist`: the warning
		const loose = new api.IgnoreStack();
		loose.push_formatignore('', '!dist/a.ts\n');
		assert.match(loose.path_shadow_warning('dist/a.ts')!, /build-output heuristic/);
		// `loose_root` is `string | null` optional, as wasm-bindgen declares it: napi-rs's
		// `Option<String>` reads `null` as it reads `undefined` (no root named), so the
		// declared type is true of both packages
		for (const unnamed of [undefined, null]) {
			assert.equal(
				loose.path_shadow_warning('dist/a.ts', unnamed),
				loose.path_shadow_warning('dist/a.ts')
			);
			assert.equal(loose.shadow_warning('dist', unnamed), loose.shadow_warning('dist'));
		}
		assert.match(loose.path_shadow_warning('dist/a.ts', 'root')!, /^root\/dist is skipped/);
		// the re-include popped, `dist` is pruned with nothing written under it
		loose.pop_override();
		assert.strictEqual(loose.path_shadow_warning('dist/a.ts'), undefined);
		// A formattable extension yields no error, spelled `undefined` like wasm's.
		assert.strictEqual(stack.unsupported_extension_error('a.ts'), undefined);
		assert.match(stack.unsupported_extension_error('a.txt')!, /unsupported file extension/);
		assert.strictEqual(stack.prettierignore_shadowed_warning('d', true, false, false), undefined);
		assert.match(stack.prettierignore_shadowed_warning('d', true, true, true)!, /shadowed/);
		assert.strictEqual(
			stack.prettierignore_outside_repo_warning('d', true, true, false),
			undefined
		);
		stack.pop_gitignore();
		assert.equal(stack.is_ignored('dist', true), false);
	});

	it('multibyte content survives, and formatting is idempotent', () => {
		const src = "const x = '€🦀';\n";
		const formatted = ok_code(api.format_typescript(src));
		assert.ok(formatted.includes('€🦀'));
		assert.equal(ok_code(api.format_typescript(formatted)), formatted);
	});

	// The loader is ESM, so a CommonJS host reaches it by dynamic import — the
	// path that works on every Node the package supports. (Node >= 22.12 also
	// allows a plain `require()` of ESM, but the `engines` floor is 22.0, so the
	// universal path is what's gated here.) `createRequire` still resolves the
	// specifier from a CJS context, which is what makes this a CJS-host test.
	it('a CommonJS host can load the package', async () => {
		const req = createRequire(loader_path);
		const resolved = req.resolve('@fuzdev/tsv');
		const from_cjs = await import(pathToFileURL(resolved).href);
		assert.equal(ok_code(from_cjs.format_typescript('const   x=1')), 'const x = 1;\n');
	});

	// The ESM half of the same claim. The CJS test above resolves through
	// `require.resolve`, which walks the `require` condition; an `import` walks
	// its own. Nothing else in this suite reaches the package by its NAME —
	// every other test opens a staged file by path, which bypasses the exports
	// map entirely — so this is the only place the `.` entry is resolved the way
	// a consumer's `import '@fuzdev/tsv'` resolves it, from a cwd inside the
	// staged install. The second half is the encapsulation: a file the map does
	// not name stays unreachable.
	it('an ESM host resolves the bare specifier, and only the named subpaths', () => {
		const probe = spawnSync(
			process.execPath,
			[
				'--input-type=module',
				'--eval',
				`const tsv = await import('@fuzdev/tsv');
const unexported = await import('@fuzdev/tsv/cli.js').then(() => 'resolved', (error) => error.code);
const locations = Object.keys(await import('@fuzdev/tsv/locations')).sort();
const parse = await import('@fuzdev/tsv/parse');
const internals = {};
for (const file of ['addon.js', 'version.js', 'tape_buffer.js', 'tape_engine.js', 'tape_decode.js', 'api_parse.js']) {
	internals[file] = await import('@fuzdev/tsv/' + file).then(() => 'resolved', (error) => error.code);
}
process.stdout.write(JSON.stringify({
	out: tsv.format_typescript('const   x=1').code,
	parsed: parse.parse_typescript('const x = 1;').ast.type,
	unexported,
	internals,
	locations
}));`
			],
			{ cwd: staged, encoding: 'utf-8' }
		);
		assert.equal(probe.status, 0, probe.stderr);
		const unexported = 'ERR_PACKAGE_PATH_NOT_EXPORTED';
		assert.deepEqual(JSON.parse(probe.stdout), {
			out: 'const x = 1;\n',
			parsed: 'Program',
			unexported,
			internals: {
				'addon.js': unexported,
				'version.js': unexported,
				'tape_buffer.js': unexported,
				'tape_engine.js': unexported,
				'tape_decode.js': unexported,
				'api_parse.js': unexported
			},
			locations: ['create_locator', 'reconstruct_locations']
		});
	});

	// The `./locations` subpath loads no addon: the bare staging has no platform package, so
	// the loader itself throws there (next test) while the subpath works.
	it('the ./locations subpath works with no platform package installed', () => {
		const probe = spawnSync(
			process.execPath,
			[
				'--input-type=module',
				'--eval',
				`const {create_locator, reconstruct_locations} = await import('@fuzdev/tsv/locations');
const src = 'a\\nbc';
const tree = {type: 'Program', start: 0, end: src.length, body: [{type: 'X', start: 2, end: 4}]};
const locator = create_locator(src, {language: 'typescript'});
process.stdout.write(JSON.stringify({
	position: locator.position_at(3),
	node: locator.loc_of(tree.body[0]),
	root: reconstruct_locations(src, tree).loc
}));`
			],
			{ cwd: staged_bare, encoding: 'utf-8' }
		);
		assert.equal(probe.status, 0, probe.stderr);
		assert.deepEqual(JSON.parse(probe.stdout), {
			position: { line: 2, column: 1 },
			node: { start: { line: 2, column: 0 }, end: { line: 2, column: 2 } },
			root: { start: { line: 1, column: 0 }, end: { line: 2, column: 2 } }
		});
	});

	it('package.json selection fields and pins are coherent', () => {
		const loader_pkg = JSON.parse(
			readFileSync(join(staged, 'node_modules', '@fuzdev', 'tsv', 'package.json'), 'utf8')
		);
		const platform_pkg = JSON.parse(
			readFileSync(join(staged, 'node_modules', '@fuzdev', `tsv-${triple}`, 'package.json'), 'utf8')
		);
		// Exact-version lockstep: every platform pin is the loader's own version.
		for (const [name, pin] of Object.entries(loader_pkg.optionalDependencies)) {
			assert.equal(pin, loader_pkg.version, `${name} must pin the loader version exactly`);
		}
		assert.equal(platform_pkg.version, loader_pkg.version);
		// The staged platform package's selection fields match its triple.
		const [os, cpu, libc] = triple.split('-');
		assert.deepEqual(platform_pkg.os, [os]);
		assert.deepEqual(platform_pkg.cpu, [cpu]);
		if (libc) assert.deepEqual(platform_pkg.libc, [libc === 'gnu' ? 'glibc' : libc]);
		assert.equal(platform_pkg.main, 'tsv_napi.node');
		// The native CLI binary ships beside the addon, executable — what the
		// loader's bin.cjs execs. Every declared platform file actually shipped.
		assert.ok(platform_pkg.files.includes(cli_binary), `files declares ${cli_binary}`);
		for (const file of platform_pkg.files) {
			const path = join(staged, 'node_modules', '@fuzdev', `tsv-${triple}`, file);
			assert.ok(existsSync(path), `declared platform file missing: ${file}`);
		}
		if (process.platform !== 'win32') {
			const mode = statSync(
				join(staged, 'node_modules', '@fuzdev', `tsv-${triple}`, cli_binary)
			).mode;
			assert.ok(mode & 0o111, 'the CLI binary must be executable');
		}
		// The loader's SUPPORTED list and its optionalDependencies must agree —
		// the build script and addon.js each carry the list, and this is the
		// gate that keeps them in sync.
		const source = readFileSync(join(dirname(loader_path), 'addon.js'), 'utf8');
		const supported = [...source.matchAll(/^\t'([a-z0-9]+-[a-z0-9-]+)'/gm)].map((m) => m[1]);
		assert.deepEqual(
			supported.map((t) => `@fuzdev/tsv-${t}`).sort(),
			Object.keys(loader_pkg.optionalDependencies).sort(),
			'npm/addon.js SUPPORTED must match the generated optionalDependencies'
		);
		// Every `files` entry the loader package declares actually shipped.
		for (const file of loader_pkg.files) {
			assert.ok(
				existsSync(join(staged, 'node_modules', '@fuzdev', 'tsv', file)),
				`declared file missing: ${file}`
			);
		}
		// Both packages carry the WHATWG notice for the entity table the binaries compile in
		// (`THIRD_PARTY_NOTICE`), declared and verbatim.
		const notice = readFileSync(
			new URL(`../${THIRD_PARTY_NOTICE.source}`, import.meta.url),
			'utf8'
		);
		for (const [label, pkg, dir] of [
			['loader', loader_pkg, 'tsv'],
			['platform', platform_pkg, `tsv-${triple}`]
		] as const) {
			assert.ok(pkg.files.includes(THIRD_PARTY_NOTICE.published), `${label} files declares NOTICE`);
			assert.equal(
				readFileSync(
					join(staged, 'node_modules', '@fuzdev', dir, THIRD_PARTY_NOTICE.published),
					'utf8'
				),
				notice,
				`${label} NOTICE is the source verbatim`
			);
		}
	});

	// over the hand-written declarations here (the wasm packages' run in `scripts/test_npm.ts`)
	register_dts_specifier_test(join(staged, 'node_modules', '@fuzdev', 'tsv'));

	// This host IS a prebuilt platform, so the bare staging exercises the
	// "supported but not installed" arm (a lockfile from another OS,
	// --omit=optional): the message must name the missing package as the remedy,
	// not list the user's own platform as prebuilt and tell them to switch engines.
	// The genuinely-unsupported arm can't be reached from a supported host.
	it('a missing platform package fails loudly, naming the package to install', async () => {
		const bare_loader = join(staged_bare, 'node_modules', '@fuzdev', 'tsv', 'index.js');
		await assert.rejects(import(pathToFileURL(bare_loader).href), (e: unknown) => {
			assert.ok(e instanceof Error);
			assert.ok(e.message.includes(triple), `message names the triple: ${e.message}`);
			assert.ok(
				e.message.includes(`npm i @fuzdev/tsv-${triple}`),
				`message names the install remedy: ${e.message}`
			);
			assert.ok(
				e.message.includes('@fuzdev/tsv-wasm'),
				`message points at the WASM fallback: ${e.message}`
			);
			return true;
		});
	});

	// The loader and the platform package are one release's two halves; a pair from two (an
	// override, a lockfile, a hand install) is refused at load, from either entry, naming both
	// versions and the reinstall — not left to surface as an undecodable tape.
	it('a platform package from another release is refused at load, naming both versions', async () => {
		const { version } = JSON.parse(
			readFileSync(join(staged, 'node_modules', '@fuzdev', 'tsv', 'package.json'), 'utf8')
		);
		for (const entry of ['index.js', 'parse.js']) {
			const path = join(staged_mismatch, 'node_modules', '@fuzdev', 'tsv', entry);
			await assert.rejects(import(pathToFileURL(path).href), (e: unknown) => {
				assert.ok(e instanceof Error);
				assert.ok(
					e.message.startsWith('@fuzdev/tsv: version mismatch'),
					`${entry}: names the mismatch: ${e.message}`
				);
				assert.ok(
					e.message.includes(`@fuzdev/tsv is ${MISMATCHED_VERSION}`),
					`${entry}: names the loader's version: ${e.message}`
				);
				assert.ok(
					e.message.includes(`@fuzdev/tsv-${triple} is ${version}`),
					`${entry}: names the addon's version: ${e.message}`
				);
				assert.ok(
					e.message.includes(`remove any override or resolution that pins @fuzdev/tsv-${triple}`),
					`${entry}: names the reinstall: ${e.message}`
				);
				return true;
			});
		}
	});

	// The matched pair: the addon reports the version both packages carry, which is why every
	// other row here loads.
	it("a matched pair loads: the addon reports the packages' version", () => {
		const loader_dir = join(staged, 'node_modules', '@fuzdev', 'tsv');
		const { version } = JSON.parse(readFileSync(join(loader_dir, 'package.json'), 'utf8'));
		const platform_pkg = JSON.parse(
			readFileSync(join(staged, 'node_modules', '@fuzdev', `tsv-${triple}`, 'package.json'), 'utf8')
		);
		assert.equal(platform_pkg.version, version);
		const addon = createRequire(join(loader_dir, 'index.js'))(`@fuzdev/tsv-${triple}`);
		assert.equal(addon.addon_version(), version);
		assert.equal(
			readFileSync(join(loader_dir, LOADER_VERSION_FILE), 'utf8'),
			loader_version_module(version)
		);
		assert.equal(typeof api.format_typescript, 'function');
	});
});

// A caller in another realm — vitest's `vmThreads` / `vmForks` pools, any `node:vm` context —
// loads the package graph into its own context, so every object the facade hands back must be
// built there: the N-API addon builds its objects in the host's main realm, and only the
// facade's copy (`read_failure`) and its own decoder stand between them and the caller. The
// unit test in `scripts/npm_api_test.ts` drives `read_failure` with a synthetic foreign
// object; this loads the real staged graph into a fresh context and asks the context's own
// constructors. ESM in a context needs `vm.SourceTextModule`, behind
// `--experimental-vm-modules`, so it runs in a child: node builtins and the `.cjs` platform
// detection come from the child's main realm, as a vm pool links them, and every `.js` module
// is evaluated in the context.
const VM_REALM_PROBE = `import vm from 'node:vm';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const loader_dir = process.env.TSV_LOADER_DIR;
const require = createRequire(import.meta.url);
const context = vm.createContext({ TextDecoder, TextEncoder });
const modules = new Map();
const synthetic = (namespace, identifier) => {
	const keys = Object.keys(namespace);
	return new vm.SyntheticModule(
		keys,
		function () {
			for (const key of keys) this.setExport(key, namespace[key]);
		},
		{ context, identifier }
	);
};
const load = (file) => {
	let module = modules.get(file);
	if (module) return module;
	const url = pathToFileURL(file).href;
	module = file.endsWith('.cjs')
		? synthetic(require(file), url)
		: new vm.SourceTextModule(readFileSync(file, 'utf8'), {
				context,
				identifier: url,
				initializeImportMeta: (meta) => {
					meta.url = url;
				}
			});
	modules.set(file, module);
	return module;
};
const link = async (specifier, referrer) => {
	if (specifier.startsWith('node:')) return synthetic({ ...(await import(specifier)) }, specifier);
	if (!specifier.startsWith('.')) throw new Error('unexpected bare specifier ' + specifier);
	return load(resolve(dirname(fileURLToPath(referrer.identifier)), specifier));
};
const entry = async (name) => {
	const module = load(resolve(loader_dir, name));
	await module.link(link);
	await module.evaluate();
	return module.namespace;
};
const root = await entry('index.js');
const parse = await entry('parse.js');

context.root = root;
context.parse = parse;
context.lone_cr = process.env.TSV_LONE_CR_SOURCE;
const verdicts = vm.runInContext(
	\`(() => {
	const own = (value, seen = new Set()) => {
		if (value === null || typeof value !== 'object' || seen.has(value)) return true;
		seen.add(value);
		return value instanceof Object && Object.values(value).every((v) => own(v, seen));
	};
	const thrown = (f) => {
		try {
			f();
		} catch (error) {
			return error;
		}
		return undefined;
	};
	const ok = (result) => result.ok === true && own(result);
	const failed = (result) => result.ok === false && own(result);
	return {
		format_ok: ok(root.format_typescript('let a=1')),
		format_parse_failure: failed(root.format_typescript('let = ;')),
		format_refusal: failed(root.format_svelte(lone_cr)),
		parse_ok: ok(parse.parse_typescript('let a = 1')),
		parse_ok_svelte: ok(parse.parse_svelte('<p>{a}</p>')),
		parse_ok_css: ok(parse.parse_css('a { color: red }')),
		parse_failure: failed(parse.parse_typescript('let = ;')),
		parse_locations_ok: ok(parse.parse_typescript('let a = 1', { locations: true })),
		parse_locations_failure: failed(parse.parse_typescript('let = ;', { locations: true })),
		strip_ok: ok(root.strip_typescript('let a: number = 1')),
		strip_refusal: failed(root.strip_typescript('enum E {}')),
		strip_parse_failure: failed(root.strip_typescript('let = ;')),
		imports_ok: ok(root.parse_imports_typescript("import a from 'b'")),
		imports_ok_svelte: ok(root.parse_imports_svelte("<script>import a from 'b'</script>")),
		imports_failure: failed(root.parse_imports_typescript('import')),
		source_type_error: thrown(() => root.format_typescript(42)) instanceof TypeError,
		options_type_error: thrown(() => parse.parse_typescript('a', { locatons: true })) instanceof TypeError
	};
})()\`,
	context
);
process.stdout.write(JSON.stringify(verdicts));
`;

describe('@fuzdev/tsv in a foreign realm (node:vm)', () => {
	it("every facade family's results and argument errors are the caller realm's own", () => {
		const probe = spawnSync(
			process.execPath,
			[
				'--experimental-vm-modules',
				'--no-warnings',
				'--input-type=module',
				'--eval',
				VM_REALM_PROBE
			],
			{
				cwd: staged,
				encoding: 'utf-8',
				env: {
					...process.env,
					TSV_LOADER_DIR: dirname(loader_path),
					TSV_LONE_CR_SOURCE: LONE_CR_TAG_COMMENT
				}
			}
		);
		assert.equal(probe.status, 0, probe.stderr);
		const verdicts: Record<string, boolean> = JSON.parse(probe.stdout);
		assert.deepEqual(
			Object.keys(verdicts).filter((name) => verdicts[name] !== true),
			[],
			'results built outside the caller realm'
		);
	});
});

// Libc detection — the one piece of the loader that decides which package to
// resolve before anything is loaded, and the one that cannot be exercised on
// the host that runs this suite: every question it asks is about a machine
// this is not. `is_musl` therefore takes its three probes as a bag, so the
// DECISION can be driven over hosts the CI matrix will never have (an Alpine
// container, a Debian box with the `musl` package installed, a runtime whose
// `process.report` is absent or partial).
register_parse_failure_suite('@fuzdev/tsv loader', api);

// The type strip's API table (`scripts/strip_suite.ts`), shared with the wasm umbrella's suite.
register_strip_api_suite('@fuzdev/tsv loader', api);

// Engine parity over the strip table: the native addon and the WASM build of one Rust
// source must return deep-equal results — the code, and every field of a refusal or a parse
// error. Skipped, not failed, where the wasm package is absent or stale, as the export-set
// claim above is.
describe('strip engine parity: @fuzdev/tsv vs @fuzdev/tsv-wasm', () => {
	it(
		'every strip row returns the same result on both engines',
		{ skip: wasm_parity_skip },
		async () => {
			const wasm = await import(pathToFileURL(wasm_package_index).href);
			const rows: Array<{ source: string; options?: StripRowOptions }> = [
				...STRIP_OK_ROWS,
				...STRIP_REFUSAL_ROWS,
				...STRIP_PARSE_ERROR_ROWS
			];
			for (const { source, options } of rows) {
				// each row at its own goal, and at each named one: the retry, and both exact reads
				for (const bag of [options, { sourceType: 'module' }, { sourceType: 'script' }]) {
					assert.deepStrictEqual(
						api.strip_typescript(source, bag),
						wasm.strip_typescript(source, bag),
						`${JSON.stringify(source)} ${JSON.stringify(bag)}`
					);
				}
			}
		}
	);
});

// The import-records table (`scripts/imports_suite.ts`), shared with the wasm umbrella's suite.
register_imports_api_suite('@fuzdev/tsv loader', api);

// Engine parity over the import records, as over the strip table: every fixture and every
// parse-failure row, at the unset goal and at each named one, deep-equal on both engines.
describe('imports engine parity: @fuzdev/tsv vs @fuzdev/tsv-wasm', () => {
	it(
		'every imports row returns the same result on both engines',
		{ skip: wasm_parity_skip },
		async () => {
			const wasm = await import(pathToFileURL(wasm_package_index).href);
			const rows = [
				...imports_fixtures().map(({ language, source }) => ({ language, source })),
				...IMPORTS_PARSE_ERROR_ROWS
			];
			for (const { language, source } of rows) {
				const name = `parse_imports_${language}`;
				const bags: Array<unknown> =
					language === 'typescript'
						? [undefined, { sourceType: 'module' }, { sourceType: 'script' }, { dialect: 'js' }]
						: [undefined];
				for (const bag of bags) {
					assert.deepStrictEqual(
						api[name](source, bag),
						wasm[name](source, bag),
						`${name} ${JSON.stringify(source)} ${JSON.stringify(bag)}`
					);
				}
			}
		}
	);
});

describe('libc detection (platform.cjs)', () => {
	/** A stub probe bag that records which probes a verdict actually asked. */
	const probe_bag = (facts: {
		musl_loader: boolean;
		mapped_libc?: string;
		reported_glibc?: string;
	}) => {
		const asked: Array<string> = [];
		return {
			asked,
			probes: {
				musl_loader: () => {
					asked.push('musl_loader');
					return facts.musl_loader;
				},
				mapped_libc: () => {
					asked.push('mapped_libc');
					return facts.mapped_libc;
				},
				reported_glibc: () => {
					asked.push('reported_glibc');
					return facts.reported_glibc;
				}
			}
		};
	};

	it('the shipped module exports the detection', () => {
		assert.equal(typeof is_musl, 'function');
		assert.equal(typeof platform_triple, 'function');
	});

	// A stock glibc system: one readdir, and nothing else is paid for. The
	// ordering IS the contract — the two probes below it cost ~2x and ~20x —
	// so the assertion is on what was asked, not only on the verdict.
	it('no musl loader ends it: gnu, with no further probe', () => {
		const { asked, probes } = probe_bag({ musl_loader: false });
		assert.equal(is_musl(probes), false);
		assert.deepEqual(asked, ['musl_loader']);
	});

	it('a musl loader with musl mapped: musl, without consulting the report', () => {
		const { asked, probes } = probe_bag({ musl_loader: true, mapped_libc: 'musl' });
		assert.equal(is_musl(probes), true);
		assert.deepEqual(asked, ['musl_loader', 'mapped_libc']);
	});

	// The case a loader gets wrong on a silent report if it stops at the file probe: a
	// glibc host that merely has musl INSTALLED carries the loader, so only the
	// mapped libc separates it from Alpine.
	it('a musl loader with glibc mapped: gnu (musl installed on a glibc host)', () => {
		const { asked, probes } = probe_bag({ musl_loader: true, mapped_libc: 'gnu' });
		assert.equal(is_musl(probes), false);
		assert.deepEqual(asked, ['musl_loader', 'mapped_libc']);
	});

	// Map unreadable (no `/proc`, or a statically linked host binary): the
	// report is the last word, and it is trusted only positively.
	it('an unreadable map falls back to the report naming a glibc runtime: gnu', () => {
		const { asked, probes } = probe_bag({ musl_loader: true, reported_glibc: '2.41' });
		assert.equal(is_musl(probes), false);
		assert.deepEqual(asked, ['musl_loader', 'mapped_libc', 'reported_glibc']);
	});

	it('an unreadable map and a silent report: musl (the loader stands)', () => {
		const { probes } = probe_bag({ musl_loader: true });
		assert.equal(is_musl(probes), true);
	});

	// The real host, against the triple the BUILD script detected (Deno-side)
	// and staged the platform package under. The loader answering differently
	// is how a `require('@fuzdev/tsv-<triple>')` misses a package that installed
	// correctly.
	it('the detected triple matches the staged platform package', () => {
		assert.equal(platform_triple(), triple);
	});
});

// The `tsv` bin — `bin.cjs`, the dispatcher that execs the platform package's
// native `tsv_cli` binary, with the shared `cli.js` (the wasm package's bin,
// staged here bound to the native loader) as its fallback. The full
// flag/exit-code matrix lives in `scripts/test_npm.ts` over the wasm copy and
// in `tests/cli_tests/` over the binary itself; what THIS suite pins is the
// dispatch — that the bin really reaches the native binary — and the
// forwarding: exit codes, stdout/stderr split, stdin piping, in-place writes.
const bin_path = join(staged, 'node_modules', '@fuzdev', 'tsv', 'bin.cjs');
const cli_path = join(staged, 'node_modules', '@fuzdev', 'tsv', 'cli.js');
/** The real `tsv_cli` binary the platform package ships — what `bin.cjs` execs. */
const native_path = join(staged, 'node_modules', '@fuzdev', `tsv-${triple}`, cli_binary);
/** Through the `tsv` bin — the `npx tsv` path, and this suite's subject. */
const run_cli = (args: Array<string>, stdin?: string) =>
	spawnSync(process.execPath, [bin_path, ...args], { encoding: 'utf-8', input: stdin });
/**
 * The native binary DIRECTLY, for the parity suites below.
 *
 * Not through `bin.cjs`, which would be one hop with a fallback in it: the
 * dispatcher degrades to `cli.js` when the binary is missing or unrunnable, so
 * a parity suite reading the "native" side through it would compare `cli.js`
 * to `cli.js` and pass every row while measuring nothing. (Verified: pointing
 * `run_cli` at `cli_path` leaves all 87 parity assertions green.) Something
 * else pins the dispatch — this leaves the parity verdicts with nothing to
 * degrade into.
 */
const run_native = (args: Array<string>, input: string | Uint8Array = '', cwd?: string) =>
	spawnSync(native_path, args, { encoding: 'utf-8', input, cwd });

/**
 * The probe that tells the native binary from the JS mirror: both bins print the same help
 * (one source, `crates/tsv_cli/help/`) and the same version, so the discriminator is a
 * message whose words are each runtime's own. Reading a file that is not there, the native
 * CLI reports Rust's `io::Error` (`... (os error 2)`, an OS code on every platform) and
 * `cli.js` Node's (`ENOENT: ...`), each after the same `Error reading file` prefix.
 */
const DISCRIMINATOR_ARGS = ['parse', join(tmpdir(), `tsv-absent-${process.pid}`, 'x.ts')];
const NATIVE_READ_ERROR = /^Error: Error reading file .*\(os error \d+\)\n$/;

describe('cli (bin.cjs): the tsv bin dispatching to the native CLI binary', () => {
	it('is wired as the package bin', () => {
		const pkg = JSON.parse(readFileSync(join(dirname(bin_path), 'package.json'), 'utf8'));
		assert.deepEqual(pkg.bin, { tsv: 'bin.cjs' });
	});

	// The dispatch discriminator (`DISCRIMINATOR_ARGS`): a read error in Rust's words can
	// only have come from the native binary.
	it('dispatches to the native binary, not the JS loop', () => {
		const result = run_cli(DISCRIMINATOR_ARGS);
		assert.equal(result.status, 2, result.stderr);
		assert.match(result.stderr, NATIVE_READ_ERROR);
	});

	// A real lockstep gate: the binary's compiled-in version (workspace
	// Cargo.toml) must equal the staged package version (read from the same
	// Cargo.toml at stage time) — a stale binary from an older checkout
	// staged into a fresh package fails here.
	it('--version reports the native binary version, in lockstep with the package', () => {
		const result = run_cli(['--version']);
		assert.equal(result.status, 0, result.stderr);
		const loader_pkg = JSON.parse(readFileSync(join(dirname(bin_path), 'package.json'), 'utf8'));
		assert.equal(result.stdout, `tsv ${loader_pkg.version}\n`);
	});

	// What npm would actually publish, on every platform — because it is the
	// one claim the package.json check above can't make. That one proves the
	// `files` array names this platform's binary and that the file is on disk;
	// this one proves npm's own packing rules then put it in the TARBALL, which
	// is what a consumer installs. Without it, `npx tsv` could silently degrade
	// to the JS mirror on a platform whose staging looked perfect.
	// The execute bit is posix-only: npm packs the on-disk mode and only chmods
	// `bin` entries at install, so a 644 there ships a broken npx — on Windows
	// there is no mode to pin. (`npm` is a .cmd there, hence the shell.)
	it('npm pack ships the CLI binary and the third-party NOTICE', () => {
		const result = spawnSync('npm', ['pack', '--dry-run', '--json'], {
			cwd: join(pkg_root, triple),
			encoding: 'utf-8',
			shell: process.platform === 'win32'
		});
		assert.equal(result.status, 0, result.stderr);
		const [report] = npm_pack_reports(result.stdout);
		assert.ok(report?.files, `npm pack reported no file list:\n${result.stdout}`);
		const entry = report.files.find((f) => f.path === cli_binary);
		assert.ok(entry, `${cli_binary} missing from the packed file list`);
		if (posix) {
			assert.ok(entry.mode & 0o111, `packed mode ${entry.mode.toString(8)} is not executable`);
		}
		// the binaries' third-party notice rides in the same tarball
		assert.ok(
			report.files.some((f) => f.path === THIRD_PARTY_NOTICE.published),
			`${THIRD_PARTY_NOTICE.published} missing from the packed file list`
		);
	});

	it('format --content prints formatted source', () => {
		const result = run_cli(['format', '--content', 'const   x=1', '--parser', 'ts']);
		assert.equal(result.status, 0, result.stderr);
		assert.equal(result.stdout, 'const x = 1;\n');
	});

	it('format --stdin reads stdin', () => {
		const result = run_cli(['format', '--stdin', '--parser', 'css'], 'a{color:red}');
		assert.equal(result.status, 0, result.stderr);
		assert.equal(result.stdout, 'a {\n\tcolor: red;\n}\n');
	});

	it('format --check --content exits 1 on would-change, 0 on clean', () => {
		assert.equal(
			run_cli(['format', '--check', '--content', 'const   x=1', '--parser', 'ts']).status,
			1
		);
		assert.equal(
			run_cli(['format', '--check', '--content', 'const x = 1;\n', '--parser', 'ts']).status,
			0
		);
	});

	it('format on invalid syntax exits 2', () => {
		const result = run_cli(['format', '--content', 'const =', '--parser', 'ts']);
		assert.equal(result.status, 2);
		assert.match(result.stderr, /Parse error/);
	});

	it('a bad --parser value exits 2 in both commands (argument-parsing error)', () => {
		for (const command of ['format', 'parse']) {
			const result = run_cli([command, '--content', 'const x = 1;', '--parser', 'bogus']);
			assert.equal(result.status, 2);
			assert.match(result.stderr, /Unknown parser type/);
		}
	});

	it('parse --content emits the span-only wire; --locations adds loc', () => {
		const bare = run_cli(['parse', '--content', 'const x = 1;', '--parser', 'ts']);
		assert.equal(bare.status, 0, bare.stderr);
		assert.doesNotMatch(bare.stdout, /"loc"/);
		assert.equal(JSON.parse(bare.stdout).type, 'Program');
		const located = run_cli([
			'parse',
			'--locations',
			'--content',
			'const x = 1;',
			'--parser',
			'ts'
		]);
		assert.equal(located.status, 0, located.stderr);
		assert.match(located.stdout, /"loc"/);
	});

	it('path mode formats in place, --jobs forwarded (real parallelism here)', () => {
		const root = mkdtempSync(join(tmpdir(), 'tsv-napi-cli-'));
		try {
			writeFileSync(join(root, 'a.ts'), 'const   a=1\n');
			writeFileSync(join(root, 'b.ts'), 'const b = 1;\n');
			const result = run_cli(['format', '--jobs', '4', root]);
			assert.equal(result.status, 0, result.stderr);
			assert.equal(result.stdout, `${join(root, 'a.ts')}\n`);
			assert.equal(readFileSync(join(root, 'a.ts'), 'utf8'), 'const a = 1;\n');
			assert.match(result.stderr, /1 formatted, 1 unchanged/);
		} finally {
			rmSync(root, { recursive: true, force: true });
		}
	});

	it('--jobs with --content exits 2 (native-CLI parity)', () => {
		const result = run_cli([
			'format',
			'--jobs',
			'2',
			'--content',
			'const x = 1;',
			'--parser',
			'ts'
		]);
		assert.equal(result.status, 2);
	});

	it('help exits 0', () => {
		const result = run_cli(['help', 'format']);
		assert.equal(result.status, 0);
		assert.match(result.stdout, /Usage: tsv format/);
	});
});

// With the CLI binary removed from the platform package, bin.cjs must degrade
// to the shared cli.js — the JS mirror of the same contract over the native
// engine — rather than fail. The discriminator inverts: the JS mirror reports a read
// error in Node's words, never Rust's.
const fallback_bin = join(staged_no_binary, 'node_modules', '@fuzdev', 'tsv', 'bin.cjs');
const run_fallback = (args: Array<string>, stdin?: string) =>
	spawnSync(process.execPath, [fallback_bin, ...args], { encoding: 'utf-8', input: stdin });

describe('cli (bin.cjs): fallback to the JS mirror without the binary', () => {
	it('serves the format contract through cli.js', () => {
		const result = run_fallback(['format', '--content', 'const   x=1', '--parser', 'ts']);
		assert.equal(result.status, 0, result.stderr);
		assert.equal(result.stdout, 'const x = 1;\n');
	});

	it('runs the JS loop, not the binary', () => {
		const result = run_fallback(DISCRIMINATOR_ARGS);
		assert.equal(result.status, 2, result.stderr);
		assert.match(result.stderr, /^Error: Error reading file .*ENOENT/);
		assert.doesNotMatch(result.stderr, NATIVE_READ_ERROR);
	});

	it('forwards the JS mirror exit codes', () => {
		assert.equal(
			run_fallback(['format', '--check', '--content', 'const   x=1', '--parser', 'ts']).status,
			1
		);
		assert.equal(run_fallback(['format', '--content', 'const =', '--parser', 'ts']).status, 2);
	});

	// With no platform package at all the mirror's engine fails to load. That is an error,
	// exit 2 — never the uncaught throw's 1, which `--check` reads as would-change.
	it('reports an engine that fails to load as an error, exit 2', () => {
		const bare_bin = join(staged_bare, 'node_modules', '@fuzdev', 'tsv', 'bin.cjs');
		const result = spawnSync(
			process.execPath,
			[bare_bin, 'format', '--check', '--content', 'const   x=1', '--parser', 'ts'],
			{ encoding: 'utf-8' }
		);
		assert.equal(result.status, 2, result.stderr);
		assert.equal(result.stdout, '');
		assert.ok(
			result.stderr.startsWith(
				`Error: @fuzdev/tsv: failed to load the native binding for ${triple}`
			),
			result.stderr
		);
		assert.doesNotMatch(result.stderr, /^\s+at /m, 'no stack trace');
	});

	// The mirror's worker pool over the NATIVE engine. Its wasm sibling gets the
	// main thread's compiled module handed across; this package exports none, so
	// its workers load the addon themselves — a different engine-binding path
	// through the same pool, and the only place it runs.
	//
	// The tree is sized from the shipped source, not a literal, for the reason
	// `scripts/test_npm.ts` spells out: parallel and sequential are DESIGNED to
	// be indistinguishable from outside, so a tree that fell under a raised
	// threshold would keep passing while exercising nothing. This copy reads
	// NATIVE_WORKER_FILE_THRESHOLD — the two engines size their pools
	// differently (there is no wasm tier-up competing for cores here), so each
	// suite must read its own engine's constant or one of them goes vacuous the
	// next time the other moves.
	// The mirror is ONE source staged into two packages, and that is now
	// load-bearing rather than tidy: cli.js carries an engine discriminant and a
	// pair of engine-specific pool constants, so a staging step that ever
	// transformed the file would break the branch this package depends on —
	// invisibly, because each suite otherwise only ever reads its own copy.
	it('is the shared cli.js verbatim, not a transformed copy', () => {
		assert.equal(
			readFileSync(join(dirname(fallback_bin), 'cli.js'), 'utf8'),
			readFileSync(new URL('../crates/tsv_wasm/npm/cli.js', import.meta.url), 'utf8'),
			'the staged cli.js differs from crates/tsv_wasm/npm/cli.js — the two packages must ship one source'
		);
	});

	it('fans a worker-sized tree onto threads, matching --jobs 1 exactly', () => {
		const source = readFileSync(join(dirname(fallback_bin), 'cli.js'), 'utf8');
		const match = /const NATIVE_WORKER_FILE_THRESHOLD = (\d+);/.exec(source);
		assert.ok(
			match,
			'could not read NATIVE_WORKER_FILE_THRESHOLD out of cli.js — did it get renamed?'
		);
		// even, so the half-unformatted split below lands on a whole number
		const count = 2 * Math.ceil((Number(match[1]) + 1) / 2);
		const dir = mkdtempSync(join(tmpdir(), 'tsv-napi-jobs-'));
		try {
			for (let i = 0; i < count; i++) {
				writeFileSync(
					join(dir, `f${i}.ts`),
					i % 2 === 0 ? `const  a${i}=${i}` : `const a${i} = ${i};\n`
				);
			}
			const one = run_fallback(['format', '--check', '--jobs', '1', dir]);
			const many = run_fallback(['format', '--check', dir]);
			assert.equal(one.status, 1, one.stderr);
			assert.equal(many.status, one.status);
			assert.equal(many.stdout, one.stdout);
			assert.equal(many.stderr, one.stderr);
			const half = count / 2;
			assert.match(many.stderr, new RegExp(`^${half} would change, ${half} unchanged$`, 'm'));
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});
});

// Flag-set parity between the two CLIs that serve the same contract. This is
// the only place both exist at once (the wasm package ships no binary), and the
// mirror's flag table is hand-written — so a flag added to argh and not to
// `cli.js`, or left in the mirror after the native CLI dropped it, drifts
// silently (the help text both print is one source, but it advertises flags; it
// does not make either bin recognize them): every other test here drives flags it names
// itself, and so only ever covers the intersection both sides already agree on.
//
// The claim is RECOGNITION, not behavior (each flag's semantics are pinned by
// the matrix in `scripts/test_npm.ts` and `tests/cli_tests/`): each side is
// handed the bare flag and must not answer with its unknown-flag error. A
// missing value or missing input is a different error and passes — that is the
// point, since it means the flag was understood. Scope is the three commands;
// the top-level `--version` / `--help` have their own tests on both sides.

/** Per command, the fewest flags its help may advertise and one it must: the vacuity
 * floor `advertised_flags` holds each parse to. */
const FLAG_FLOORS: Record<string, { min: number; anchor: string }> = {
	format: { min: 5, anchor: '--parser' },
	parse: { min: 5, anchor: '--parser' },
	strip: { min: 3, anchor: '--check' }
};

/** The `--flag`s a help text advertises. Two vacuity checks come with it: a
 * regex that quietly matched nothing would make every assertion below pass. */
const advertised_flags = (help: string, source: string, command: string): Array<string> => {
	const options = help.slice(help.indexOf('\nOptions:'));
	const flags = [...options.matchAll(/^ {2}(--[a-z0-9-]+)/gm)]
		.map((m) => m[1])
		// `--help` is argh's help trigger, not a command flag: both bins answer it
		// with the help itself, so it has no recognition to probe.
		.filter((flag) => flag !== '--help');
	const { min, anchor } = FLAG_FLOORS[command]!;
	assert.ok(flags.length >= min, `parsed too few flags from ${source}: ${flags}`);
	assert.ok(flags.includes(anchor), `parsed no ${anchor} from ${source}: ${flags}`);
	return flags;
};

const run_mirror = (args: Array<string>, input: string | Uint8Array = '', cwd?: string) =>
	spawnSync(process.execPath, [cli_path, ...args], { encoding: 'utf-8', input, cwd });

// The three parity suites below all compare `run_native` against `run_mirror`,
// and a faithful mirror compared against ITSELF passes every row — so a runner
// quietly pointing at the wrong bin would leave 38 green assertions measuring
// nothing. `run_native` spawns the binary with no dispatcher in between, which
// removes the way that happens by accident; this pins the rest. A read error is
// worded by each runtime (`DISCRIMINATOR_ARGS`), so one probe separates the two bins
// in both directions.
describe('parity anchor: the two bins under comparison really are the two bins', () => {
	it('run_native reaches the binary, and run_mirror does not', () => {
		const native = run_native(DISCRIMINATOR_ARGS);
		assert.equal(native.status, 2, native.stderr);
		assert.match(
			native.stderr,
			NATIVE_READ_ERROR,
			'the native runner is not reaching the real binary — every parity row below is vacuous'
		);
		const mirror = run_mirror(DISCRIMINATOR_ARGS);
		assert.equal(mirror.status, 2, mirror.stderr);
		assert.doesNotMatch(
			mirror.stderr,
			NATIVE_READ_ERROR,
			'the mirror runner is reaching the native binary — every parity row below is vacuous'
		);
	});
});

describe('flag parity: the native CLI and cli.js recognize the same flags', () => {
	for (const command of ['format', 'parse', 'strip']) {
		it(`${command}: every flag the native CLI advertises, cli.js recognizes`, () => {
			const help = run_native(['help', command]);
			assert.equal(help.status, 0, help.stderr);
			const flags = advertised_flags(help.stdout, `the native \`${command}\` help`, command);
			for (const flag of flags) {
				const result = run_mirror([command, flag]);
				assert.doesNotMatch(
					result.stderr,
					/Unknown option/,
					`cli.js does not know \`${command} ${flag}\`, which the native CLI advertises`
				);
			}
		});

		it(`${command}: every flag cli.js advertises, the native CLI recognizes`, () => {
			const help = run_mirror(['help', command]);
			assert.equal(help.status, 0, help.stderr);
			const flags = advertised_flags(help.stdout, `cli.js's \`${command}\` help`, command);
			for (const flag of flags) {
				const result = run_native([command, flag]);
				assert.doesNotMatch(
					result.stderr,
					/Unrecognized argument/,
					`the native CLI does not know \`${command} ${flag}\`, which cli.js advertises`
				);
			}
		});
	}
});

// Message PRECEDENCE parity. The suite above pins that both CLIs RECOGNIZE the
// same flags; this pins what they SAY when several are wrong at once. Order is
// real contract: each command validates in a fixed sequence, so a doubly-bad
// invocation has exactly one right answer, and the mirror re-states that
// sequence by hand — the shape that drifts silently, since every other test
// here drives one fault at a time and so only ever sees the winner it already
// expected.
//
// Every row is a usage error that lands BEFORE any file is touched, so the
// table needs no fixture tree; `x.ts` is a name, never a file. Three claims per
// row: the two bins exit alike, on the code the row names; their stderr is
// byte-identical; and it is still the message the row is about (without which a
// row whose case stopped being reachable would pass on two identical
// somethings). argh's own parse failures are rows too — `cli.js` transcribes
// argh's grammar and its words — and the rows stop only where the messages stop
// being either's (the OS words its own errors).
const USAGE_ROWS: Array<{ args: Array<string>; exit: number; says: string }> = [
	// `format` — the single-input mode, in its validation order
	{ args: ['format'], exit: 2, says: 'No input provided' },
	{ args: ['format', '--content', 'x'], exit: 2, says: '--content requires --parser' },
	{
		args: ['format', '--stdin', '--parser', 'ts', 'x.ts'],
		exit: 2,
		says: '--content, --stdin and a file path are exclusive; give one'
	},
	{
		args: ['format', '--content', 'x', '--parser', 'ts', '--jobs', '2'],
		exit: 2,
		says: '--jobs applies to file paths'
	},
	{
		args: ['format', '--content', 'x', '--parser', 'ts', '--list'],
		exit: 2,
		says: '--list applies to file paths'
	},
	{
		args: ['format', '--content', 'x', '--parser', 'ts', '--source-type', 'bogus'],
		exit: 2,
		says: "invalid --source-type 'bogus'"
	},
	{
		args: ['format', '--content', 'a{color:red}', '--parser', 'css', '--source-type', 'script'],
		exit: 2,
		says: '--source-type is only supported for typescript'
	},
	// `format` — path mode
	{ args: ['format', '--parser', 'ts', 'x.ts'], exit: 2, says: '--parser applies to' },
	{
		args: ['format', '--source-type', 'script', 'x.ts'],
		exit: 2,
		says: '--source-type applies to'
	},
	{ args: ['format', '--list', '--check', 'x.ts'], exit: 2, says: '--list and --check' },
	// `parse` — a directory is refused by name, ahead of the extension check
	{ args: ['parse', '.'], exit: 2, says: '.: is a directory (one file is expected)' },
	// PRECEDENCE — each row is faulty in two or more ways, and names the winner
	{
		args: ['format', '--content', 'x', '--parser', 'ts', '--jobs', '2', '--list', 'x.ts'],
		exit: 2,
		says: '--content, --stdin and a file path are exclusive; give one'
	},
	{
		args: ['format', '--content', 'x', '--parser', 'ts', '--jobs', '2', '--list'],
		exit: 2,
		says: '--jobs applies to file paths'
	},
	{
		// the mode refusals precede the source type, which precedes the parser
		args: ['format', '--content', 'x', '--list', '--source-type', 'bogus'],
		exit: 2,
		says: '--list applies to file paths'
	},
	{
		args: ['format', '--content', 'x', '--source-type', 'bogus'],
		exit: 2,
		says: "invalid --source-type 'bogus'"
	},
	{
		// a bad VALUE outranks the language that has no source type at all
		args: ['format', '--content', 'x', '--parser', 'css', '--source-type', 'bogus'],
		exit: 2,
		says: "invalid --source-type 'bogus'"
	},
	{
		args: ['format', '--parser', 'ts', '--source-type', 'script', 'x.ts'],
		exit: 2,
		says: '--parser applies to'
	},
	{
		args: ['format', '--parser', 'ts', '--list', '--check', 'x.ts'],
		exit: 2,
		says: '--parser applies to'
	},
	{
		args: ['format', '--source-type', 'script', '--list', '--check', 'x.ts'],
		exit: 2,
		says: '--source-type applies to'
	},
	// `parse` — the same questions, the same usage-error code
	{ args: ['parse'], exit: 2, says: 'No input provided' },
	{ args: ['parse', '--content', 'x'], exit: 2, says: '--content requires --parser' },
	{
		args: ['parse', '--content', 'x', '--source-type', 'bogus'],
		exit: 2,
		says: "invalid --source-type 'bogus'"
	},
	{
		args: ['parse', '--content', 'x', '--parser', 'css', '--source-type', 'bogus'],
		exit: 2,
		says: "invalid --source-type 'bogus'"
	},
	// `--dialect` — the refusals `--source-type` has, each behind that flag's own; a strip
	// takes no dialect, so there it is no flag at all
	...['format', 'parse'].flatMap((command) => [
		{
			args: [command, '--content', 'x', '--parser', 'ts', '--dialect', 'JS'],
			exit: 2,
			says: "invalid --dialect 'JS' (expected 'js' or 'ts')"
		},
		{
			args: [command, '--content', 'x', '--parser', 'svelte', '--dialect', 'ts'],
			exit: 2,
			says: '--dialect is only supported for typescript'
		},
		{
			args: [command, '--stdin', '--parser', 'css', '--dialect', 'js'],
			exit: 2,
			says: '--dialect is only supported for typescript'
		},
		{
			args: [command, '--content', 'x', '--dialect', 'bogus', '--source-type', 'bogus'],
			exit: 2,
			says: "invalid --source-type 'bogus'"
		},
		{
			args: [command, '--content', 'x', '--dialect', 'bogus'],
			exit: 2,
			says: "invalid --dialect 'bogus'"
		},
		{
			args: [
				...[command, '--content', 'x', '--parser', 'css'],
				...['--dialect', 'js', '--source-type', 'script']
			],
			exit: 2,
			says: '--source-type is only supported for typescript'
		},
		{ args: [command, '--dialect'], exit: 2, says: "No value provided for option '--dialect'." },
		{
			args: [command, '--dialect', 'js', '--dialect', 'ts'],
			exit: 2,
			says: 'duplicate values provided'
		}
	]),
	{ args: ['parse', 'x.css', '--dialect', 'js'], exit: 2, says: '--dialect is only supported' },
	{ args: ['format', '--dialect', 'js', 'x.ts'], exit: 2, says: '--dialect applies to' },
	{
		args: ['format', '--dialect', 'bogus', '--list', '--check', 'x.ts'],
		exit: 2,
		says: '--dialect applies to'
	},
	{
		args: ['format', '--dialect', 'js', '--source-type', 'script', 'x.ts'],
		exit: 2,
		says: '--source-type applies to'
	},
	{
		args: ['strip', '--content', 'x', '--dialect', 'js'],
		exit: 2,
		says: 'Unrecognized argument: --dialect'
	},
	// ONE INPUT — any two of a path, --content and --stdin, and all three, on every
	// command; asked ahead of every other argument check
	...['parse', 'format', 'strip'].flatMap((command) =>
		[
			['--content', 'x', 'x.ts'],
			['--stdin', 'x.ts'],
			['--content', 'x', '--stdin'],
			['--content', 'x', '--stdin', 'x.ts']
		].map((inputs) => ({
			args: [command, ...inputs, ...(command === 'strip' ? [] : ['--parser', 'ts'])],
			exit: 2,
			says: '--content, --stdin and a file path are exclusive; give one'
		}))
	),
	{
		args: ['parse', '--content', 'x', 'x.ts'],
		exit: 2,
		says: '--content, --stdin and a file path are exclusive; give one'
	},
	{
		args: ['parse', '--stdin', '--content', 'x', '--source-type', 'bogus'],
		exit: 2,
		says: '--content, --stdin and a file path are exclusive; give one'
	},
	{
		args: ['format', '--content', 'x', 'x.ts'],
		exit: 2,
		says: '--content, --stdin and a file path are exclusive; give one'
	},
	{
		args: ['format', '--content', 'x', '--stdin', '--jobs', '2', '--list'],
		exit: 2,
		says: '--content, --stdin and a file path are exclusive; give one'
	},
	{
		args: ['format', '--stdin', '--parser', 'ts', '--source-type', 'script', 'x.ts'],
		exit: 2,
		says: '--content, --stdin and a file path are exclusive; give one'
	},
	{
		args: ['strip', '--content', 'x', '--source-type', 'script', 'x.ts'],
		exit: 2,
		says: '--content, --stdin and a file path are exclusive; give one'
	},
	{
		args: ['strip', '--stdin', '--content', 'x', '--source-type', 'bogus'],
		exit: 2,
		says: '--content, --stdin and a file path are exclusive; give one'
	},
	// argh's own grammar, transcribed by the mirror (`parse_argv`):
	// no inline values, no short flags, a value-taking flag with nothing after it,
	// and the extra positional refused before any value is looked at
	{
		args: ['format', '--content=x', '--parser', 'ts'],
		exit: 2,
		says: 'Unrecognized argument: --content=x'
	},
	{ args: ['format', '--check=1', 'x.ts'], exit: 2, says: 'Unrecognized argument: --check=1' },
	{ args: ['format', '-x', 'x.ts'], exit: 2, says: 'Unrecognized argument: -x' },
	{ args: ['format', '-', 'x.ts'], exit: 2, says: 'Unrecognized argument: -' },
	{ args: ['format', '--content'], exit: 2, says: "No value provided for option '--content'." },
	{ args: ['help', 'bogus'], exit: 2, says: 'Unrecognized argument: bogus' },
	{
		args: ['parse', 'a.ts', 'b.ts', '--source-type', 'bogus'],
		exit: 2,
		says: 'Unrecognized argument: b.ts'
	},
	// a help word sets a flag and parsing CONTINUES: a later flag refuses, an earlier
	// bad value or a later extra positional still errors, and a help word ahead of the
	// subcommand is handed down to it
	{ args: ['format', 'help', '--check'], exit: 2, says: 'Trailing arguments are not allowed' },
	{ args: ['--help', '--version'], exit: 2, says: 'Trailing arguments are not allowed' },
	{ args: ['help', 'format', '--check'], exit: 2, says: 'Trailing arguments are not allowed' },
	{
		args: ['format', '--parser', 'bogus', 'help'],
		exit: 2,
		says: "Error parsing option '--parser' with value 'bogus'"
	},
	{ args: ['parse', 'a.ts', 'b.ts', 'help'], exit: 2, says: 'Unrecognized argument: b.ts' },
	{ args: ['help', 'parse', 'a', 'b'], exit: 2, says: 'Unrecognized argument: b' },
	// values are parsed with argv: a duplicate, an unparseable width, argv order kept
	{
		args: ['format', '--parser', 'ts', '--parser', 'css', '--bogus'],
		exit: 2,
		says: 'duplicate values provided'
	},
	{ args: ['format', '--jobs', 'abc', 'x.ts'], exit: 2, says: 'invalid digit found in string' },
	{ args: ['parse', 'a.ts', 'b.ts', '--bogus'], exit: 2, says: 'Unrecognized argument: b.ts' },
	{
		args: ['parse', '--parser', 'bogus', 'a.ts', 'b.ts'],
		exit: 2,
		says: "Error parsing option '--parser' with value 'bogus'"
	},
	// a flag named like an `Object.prototype` key is as unrecognized as any other
	{
		args: ['format', '--constructor', 'a.ts'],
		exit: 2,
		says: 'Unrecognized argument: --constructor'
	},
	{ args: ['bogus'], exit: 2, says: 'Unrecognized argument: bogus' },
	// no subcommand at all: argh's required-subcommand refusal, word for word
	{ args: [], exit: 2, says: 'One of the following subcommands must be present' }
];

/** Rows that SUCCEED on both bins with byte-identical stdout: the word `help` in a
 * subcommand's argv prints that subcommand's help (argh's help word, which the
 * mirror once took for a path and formatted a directory named `help`) — the same
 * bytes, from one source — and a value-taking flag takes the next word verbatim even
 * when it is flag-shaped. */
const STDOUT_ROWS: Array<{ args: Array<string>; starts: string }> = [
	{ args: ['format', 'help'], starts: 'Usage: tsv format' },
	{ args: ['format', '--check', 'help', 'extra'], starts: 'Usage: tsv format' },
	{ args: ['parse', 'help'], starts: 'Usage: tsv parse' },
	{ args: ['help', 'help'], starts: 'Usage: tsv' },
	{ args: ['--help', 'format'], starts: 'Usage: tsv format' },
	{ args: ['--help'], starts: 'Usage: tsv <command>' },
	{ args: ['help', 'strip'], starts: 'Usage: tsv strip' },
	{ args: ['--help', '--', 'parse'], starts: 'Usage: tsv parse' },
	{ args: ['format', '--content', '--check', '--parser', 'ts'], starts: '--check;\n' }
];

describe('message parity: the native CLI and cli.js refuse in the same order', () => {
	for (const { args, exit, says } of USAGE_ROWS) {
		it(`${args.join(' ')} → exit ${exit}, ${says}`, () => {
			const native = run_native(args);
			const mirror = run_mirror(args);
			assert.equal(native.status, exit, `native stderr: ${native.stderr}`);
			assert.equal(mirror.status, exit, `cli.js stderr: ${mirror.stderr}`);
			assert.equal(mirror.stderr, native.stderr, 'the two bins must word this refusal alike');
			// A plain substring, not a regex: every `says` is literal text, and
			// hand-escaping it for `assert.match` only invents a way to get the
			// escape set wrong.
			assert.ok(
				native.stderr.includes(says),
				`the row's own message is gone; both bins now say: ${native.stderr}`
			);
		});
	}

	for (const { args, starts } of STDOUT_ROWS) {
		it(`${args.join(' ')} → exit 0, stdout ${JSON.stringify(starts)}`, () => {
			// a directory named `help` holding an unformatted file: the row is also
			// the proof that neither bin formats it
			const dir = mkdtempSync(join(tmpdir(), 'tsv-help-word-'));
			try {
				mkdirSync(join(dir, 'help'));
				writeFileSync(join(dir, 'help', 'c.ts'), 'const  z=1\n');
				const native = run_native(args, '', dir);
				const mirror = run_mirror(args, '', dir);
				assert.equal(native.status, 0, `native stderr: ${native.stderr}`);
				assert.equal(mirror.status, 0, `cli.js stderr: ${mirror.stderr}`);
				assert.ok(native.stdout.startsWith(starts), `native stdout: ${native.stdout}`);
				assert.equal(mirror.stdout, native.stdout, 'the two bins must print the same bytes');
				assert.equal(readFileSync(join(dir, 'help', 'c.ts'), 'utf-8'), 'const  z=1\n');
			} finally {
				rmSync(dir, { recursive: true, force: true });
			}
		});
	}

	// A parse failure's message is the engine's on both bins — the native CLI's
	// `tsv_lang::Error` and the binding's, one Rust type — and its `line:col` header is the
	// error's point in the file's own coordinates, on the format path too, whose parse
	// reads the CR-folded text. A CRLF file with an astral character ahead of the error
	// is where a header computed over the folded text, or counted in code points, would
	// part the two.
	it('a parse failure prints the same error on both bins, format and parse', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-syntax-error-'));
		try {
			const files: Array<[string, string]> = [
				['a.ts', "const a = '𝒜';\r\nconst = ;\r\n"],
				['b.svelte', "<script>\r\n\tlet a = '𝒜';\r\n\tconst = ;\r\n</script>\r\n"],
				['c.css', 'a {\r\n\tcontent: "𝒜";\r\n}\r\n𝒜 } b {}\r\n']
			];
			for (const [name, source] of files) {
				const path = join(dir, name);
				writeFileSync(path, source);
				for (const command of ['format', 'parse']) {
					const native = run_native([command, path]);
					const mirror = run_mirror([command, path]);
					assert.equal(native.status, command === 'format' ? 2 : 1, native.stderr);
					assert.equal(mirror.status, native.status, mirror.stderr);
					assert.equal(mirror.stderr, native.stderr, `${command} ${name}`);
					assert.match(native.stderr, /\n[0-9]+:[0-9]+ /, 'a located error');
				}
				assert.equal(readFileSync(path, 'utf8'), source, 'neither bin rewrote the file');
			}
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// The format refusal of a source that parses is positionless, and no parse error:
	// both bins print it after `Error: ` on a single input — the native CLI reading the
	// `tsv_lang::Error`'s missing position, the mirror the facade's plain `Error` — and after
	// the path, with no prefix, in path mode.
	it('a format refusal prints the same error on both bins, never as a parse error', () => {
		const args = ['format', '--content', LONE_CR_TAG_COMMENT, '--parser', 'svelte'];
		const native = run_native(args);
		const mirror = run_mirror(args);
		assert.equal(native.status, 2, native.stderr);
		assert.equal(mirror.status, 2, mirror.stderr);
		assert.equal(mirror.stderr, native.stderr);
		assert.ok(native.stderr.startsWith(`Error: ${LONE_CR_REFUSAL}\n`), native.stderr);
		const dir = mkdtempSync(join(tmpdir(), 'tsv-refusal-'));
		try {
			const path = join(dir, 'a.svelte');
			writeFileSync(path, LONE_CR_TAG_COMMENT);
			const native = run_native(['format', path]);
			const mirror = run_mirror(['format', path]);
			assert.equal(native.status, 2, native.stderr);
			assert.equal(mirror.status, 2, mirror.stderr);
			assert.equal(mirror.stderr, native.stderr);
			assert.ok(native.stderr.includes(`${path}: ${LONE_CR_REFUSAL}`), native.stderr);
			assert.equal(readFileSync(path, 'utf8'), LONE_CR_TAG_COMMENT, 'neither bin wrote it');
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// `--pretty` is a re-serialization on the mirror (`JSON.stringify(JSON.parse(…))`)
	// and a byte re-indent natively, and the two are held byte-identical — which
	// rests on three writer facts (ECMAScript number spelling, no integer-like keys,
	// serde's escape set), so it is pinned rather than argued. The sample carries the
	// tokens that would part them: a large integer, a float at the exponent switch,
	// a tiny float, a lone surrogate, U+2028, an astral char, and nesting.
	it('parse --pretty is byte-identical on both bins', () => {
		const sample =
			'const a = [9007199254740993, 1e21, 1e-7, 0.000001, "\\ud800", "\u2028", "😀", [[[{}]]], 1_0n, /x/g];\n';
		const args = ['parse', '--pretty', '--content', sample, '--parser', 'typescript'];
		const native = run_native(args);
		const mirror = run_mirror(args);
		assert.equal(native.status, 0, native.stderr);
		assert.equal(mirror.status, 0, mirror.stderr);
		assert.ok(native.stdout.includes('\t"type": "Program"'), 'the pretty form is tab-indented');
		assert.equal(mirror.stdout, native.stdout);
	});

	// The mirror serializes the decoded tree in JS, and `JSON.stringify` can recurse per nesting
	// level on the JS stack, which a tree the native engine parsed fine outgrows; on that
	// `RangeError` it serializes from an explicit stack instead (`stringify_iteratively`), so
	// the deepest tree the engine accepts prints, exit 0, byte for byte the native wire, as the
	// native bin prints it — whatever stack the mirror runs on.
	// The input is the deepest flat `+` chain the spine limit admits, found by bisecting on
	// the engine itself so the test follows the limit's constants rather than restating them
	// (`docs/cli.md` §The depth limits; `tests/depth_limit.rs` grades the limit) — a `+` chain
	// nests to the left, one wire level per operator, so it is as deep a tree as the engine
	// accepts. The mirror runs on about half Node's default stack. Where `JSON.stringify`
	// recurses for the compact form (before V8's recursion-free fast path), that tree outgrows
	// it and the compact and `--locations` legs take the fallback; on a Node with that fast path
	// only `--pretty`, which always takes the recursive path, does. So `--pretty` is graded on a
	// shallower chain under a still smaller stack, which reaches the fallback on every Node (at
	// the deepest tree its output is hundreds of megabytes of indent). That stack still leaves
	// Node's own module bootstrap room: macOS runners need more of it than Linux, and one sized
	// to the Linux minimum overflowed in the bootstrap, before `cli.js` ran. The `--locations` leg
	// is byte-equal too: the decoder builds `loc` in the native wire's key order.
	it('a tree too deep for JSON.stringify prints on the mirror as the native bin prints it', () => {
		const chain = (terms: number) => `x = ${Array.from({ length: terms }, () => '1').join('+')};\n`;
		let [accepted, refused] = [2, 2 * 6_000];
		assert.equal(api.parse_typescript(chain(refused)).ok, false, 'past the spine limit');
		while (refused - accepted > 1) {
			const mid = (accepted + refused) >> 1;
			if (api.parse_typescript(chain(mid)).ok) accepted = mid;
			else refused = mid;
		}
		const deep = chain(accepted);
		const too_long = run_mirror(['parse', '--content', chain(refused), '--parser', 'typescript']);
		assert.equal(too_long.status, 1, too_long.stderr);
		assert.match(too_long.stderr, /^Parse error: Chain of .* exceeds tsv's length limit\n/);
		const mirror_at = (stack_size: number, args: Array<string>) =>
			spawnSync(process.execPath, [`--stack-size=${stack_size}`, cli_path, ...args], {
				encoding: 'utf-8',
				maxBuffer: 1024 * 1024 * 1024
			});
		const compact = ['parse', '--content', deep, '--parser', 'typescript'];
		const native = spawnSync(native_path, compact, {
			encoding: 'utf-8',
			maxBuffer: 1024 * 1024 * 1024
		});
		assert.equal(native.status, 0, native.stderr);
		const mirror = mirror_at(500, compact);
		assert.equal(mirror.status, 0, mirror.stderr);
		assert.ok(mirror.stdout === native.stdout, "the compact wire is the native bin's");
		const with_locations = ['parse', '--locations', ...compact.slice(1)];
		const located = mirror_at(500, with_locations);
		assert.equal(located.status, 0, located.stderr);
		const native_located = spawnSync(native_path, with_locations, {
			encoding: 'utf-8',
			maxBuffer: 1024 * 1024 * 1024
		});
		assert.equal(native_located.status, 0, native_located.stderr);
		assert.ok(located.stdout === native_located.stdout, "the --locations wire is the native bin's");
		const shallow = ['parse', '--pretty', '--content', chain(3_000), '--parser', 'typescript'];
		const pretty_native = spawnSync(native_path, shallow, {
			encoding: 'utf-8',
			maxBuffer: 1024 * 1024 * 1024
		});
		assert.equal(pretty_native.status, 0, pretty_native.stderr);
		const pretty = mirror_at(200, shallow);
		assert.equal(pretty.status, 0, pretty.stderr);
		assert.ok(pretty.stdout === pretty_native.stdout, "the --pretty wire is the native bin's");
	});

	// `parse --locations`: the native bin writes `loc` with its Rust emitter, the mirror
	// through the facade's `{locations: true}` — the tape decoder's loc mode. One definition,
	// two implementations, built in one key order (`loc` after `end`, `name_loc` after
	// `name`), so the bytes must be equal. The sources reach `name_loc`, the `character`
	// positions, a lone CR / U+2028 (each document's own line rule), and a leading BOM. The
	// default wire stays byte-identical on both bins.
	it('parse --locations and the default wire are byte-identical on both bins', () => {
		const cases: Array<[string, string]> = [
			['typescript', 'let a = 1;\rlet b = { c: [2, "\u2028"] };\r\nfunction f(x) { return x; }\n'],
			// every number spelling and string escape class the stringified tree must reproduce:
			// exponent forms, the fixed decade, Infinity, BigInts and a regex (acorn's `bigint` and
			// `RegExp` in the tree, the wire's digits and `{}` in the output), controls, lone
			// surrogates
			[
				'typescript',
				'x = [1e21, 1e-7, 0.000001, 0.0000015, 123456789012345680000, 5e-324, 1e400, 0x1F, 10n, 0x1_0n, /a(b)/gu];\n' +
					'y = ["\\u0001\\b\\t\\u2028\\ud800\\"\\\\", `a${1}\\u{1F600}`, \'\\uDC00\'];\n'
			],
			[
				'svelte',
				'\ufeff<script lang="ts">\nlet x: number = 1;\u2028let y = 2;\n</script>\n<div /* c */ class="a" {x} on:click|once={f}>\n\t{#each xs as { a }, i (a)}{a}{/each}\n\t{@const k = x}\n</div>\n{#snippet s(p)}{p}{/snippet}\n<style>\np { color: red; }\n</style>\n'
			],
			['css', '/* c */\na {\r\n\tcolor: red;\r}\n@media (x) { p::after { content: "😀"; } }\n']
		];
		for (const [parser, source] of cases) {
			const extras = parser === 'typescript' ? [[], ['--source-type', 'script']] : [[]];
			for (const extra of extras) {
				const located = ['parse', '--locations', ...extra, '--content', source, '--parser', parser];
				const native = run_native(located);
				const mirror = run_mirror(located);
				assert.equal(native.status, 0, native.stderr);
				assert.equal(mirror.status, 0, mirror.stderr);
				assert.match(native.stdout, /"loc"/);
				assert.equal(mirror.stdout, native.stdout, `${parser} ${extra}`);
				const span = ['parse', ...extra, '--content', source, '--parser', parser];
				assert.equal(run_mirror(span).stdout, run_native(span).stdout, `${parser} default wire`);
			}
		}
	});

	// What a source is read as, on both bins: `--dialect` over a file's extension, the
	// extension, then TypeScript.
	it('both bins read a source in the language --dialect names', () => {
		const source = 'f(a<b, c>(d));\n';
		const dir = mkdtempSync(join(tmpdir(), 'tsv-dialect-'));
		try {
			const same = (args: Array<string>): string => {
				const native = run_native(args);
				const mirror = run_mirror(args);
				assert.equal(native.status, 0, native.stderr);
				assert.equal(mirror.status, 0, mirror.stderr);
				assert.equal(mirror.stdout, native.stdout, args.join(' '));
				return native.stdout;
			};
			const comparisons = (wire: string): number => wire.split('BinaryExpression').length - 1;
			const flags: Array<[Array<string>, 'js' | 'ts' | undefined]> = [
				[[], undefined],
				[['--dialect', 'js'], 'js'],
				[['--dialect', 'ts'], 'ts']
			];
			for (const [flag, named] of flags) {
				const text = ['--content', source, '--parser', 'ts', ...flag];
				assert.equal(
					same(['format', ...text]),
					named === 'js' ? 'f(a < b, c > d);\n' : source,
					String(named)
				);
				assert.equal(comparisons(same(['parse', ...text])), named === 'js' ? 2 : 0);
				for (const extension of ['js', 'ts'] as const) {
					const file = join(dir, `a.${extension}`);
					writeFileSync(file, source);
					for (const parser of [[], ['--parser', 'typescript']]) {
						assert.equal(
							comparisons(same(['parse', file, ...parser, ...flag])),
							(named ?? extension) === 'js' ? 2 : 0,
							`${extension} as ${named}`
						);
					}
				}
			}
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// The `format` help hand-restates the extension list (`crates/tsv_cli/help/format.txt`,
	// which the mirror carries generated), so it is held against the list the binding
	// renders from `tsv_discover::FORMATTABLE_EXTENSIONS` — the same const the native help
	// is pinned to by `tests/cli_tests/`. A ninth language then cannot ship a help naming
	// eight.
	it('the mirror help names exactly the extensions the binding formats', () => {
		const mirror = run_mirror(['help', 'format']);
		assert.equal(mirror.status, 0, mirror.stderr);
		const empty = mkdtempSync(join(tmpdir(), 'tsv-help-ext-'));
		try {
			// the binding's list, rendered `/`-joined by the nothing-in-scope refusal
			const refused = run_mirror(['format', empty]);
			const match = /no unignored (\S+) files in scope/.exec(refused.stderr);
			assert.ok(match, refused.stderr);
			assert.ok(
				mirror.stdout.includes(match[1]),
				`help says ${JSON.stringify(mirror.stdout)}, the binding formats ${match[1]}`
			);
		} finally {
			rmSync(empty, { recursive: true, force: true });
		}
	});

	// The nothing-in-scope refusal, which needs a real empty directory and so cannot
	// be a `USAGE_ROWS` entry. It is the one refusal whose text is *derived* on the
	// native side — rendered from `tsv_discover::FORMATTABLE_EXTENSIONS`, the const the
	// discovery filter itself reads — while `cli.js` restates the finished sentence by
	// hand (as it does `clamp_worker_count` and `Goal::from_extension`). So this row is
	// what makes a ninth formattable extension fail here instead of shipping two bins
	// that name different sets.
	it(`format <empty dir> → exit 2, both bins name the same extension set`, () => {
		const args = ['format', empty_dir];
		const native = run_native(args);
		const mirror = run_mirror(args);
		assert.equal(native.status, 2, `native stderr: ${native.stderr}`);
		assert.equal(mirror.status, 2, `cli.js stderr: ${mirror.stderr}`);
		assert.equal(mirror.stderr, native.stderr, 'the two bins must word this refusal alike');
		assert.ok(
			native.stderr.includes('No files to format'),
			`the row's own message is gone; both bins now say: ${native.stderr}`
		);
	});
});

// Invalid UTF-8. The native CLI reads every file and stdin with Rust's
// `read_to_string`, which REFUSES invalid bytes; Node's
// `readFileSync(path, 'utf-8')` substitutes U+FFFD and returns a string that
// looks fine. On the format path that is not a wrong message but DATA LOSS:
// a lone stray byte inside a string literal still parses after the
// substitution, so a mirror reading that way would write the repaired text back
// over the author's file and report `1 formatted`, exit 0, where the native CLI
// refuses and leaves the bytes alone. `cli.js` decodes strictly
// (`decode_source`), throwing Rust's own wording so the refusals read alike.
//
// The file-untouched assertion is the one that matters: an exit code can be
// argued about, a rewritten byte cannot.
describe('invalid UTF-8 parity: both CLIs refuse, and neither rewrites the file', () => {
	/** Valid TypeScript except for one invalid UTF-8 byte inside a string —
	 * the shape that survives a lossy decode and therefore gets written back. */
	const bad_bytes = Buffer.concat([
		Buffer.from("const   s = '"),
		Buffer.from([0xff]),
		Buffer.from("hi';\n")
	]);

	const write_case = (name: string): string => {
		const file = join(utf8_dir, name);
		writeFileSync(file, bad_bytes);
		return file;
	};

	it('format <path> refuses on both, and leaves every byte in place', () => {
		const native_file = write_case('native.ts');
		const mirror_file = write_case('mirror.ts');
		const native = run_native(['format', native_file]);
		const mirror = run_mirror(['format', mirror_file]);
		assert.equal(native.status, 2, `native: ${native.stderr}`);
		assert.equal(mirror.status, 2, `cli.js formatted a file it could not read: ${mirror.stderr}`);
		assert.ok(
			readFileSync(native_file).equals(bad_bytes),
			'the native CLI rewrote a file it refused'
		);
		assert.ok(
			readFileSync(mirror_file).equals(bad_bytes),
			'cli.js rewrote the invalid bytes — U+FFFD substitution reached the disk'
		);
		// same refusal, modulo the two different filenames
		const strip = (text: string, file: string) => text.split(file).join('<path>');
		assert.equal(strip(mirror.stderr, mirror_file), strip(native.stderr, native_file));
		assert.match(native.stderr, /read failed: stream did not contain valid UTF-8/);
	});

	it('parse <path> refuses on both rather than emitting a mangled AST', () => {
		const native_file = write_case('native_parse.ts');
		const mirror_file = write_case('mirror_parse.ts');
		const native = run_native(['parse', native_file]);
		const mirror = run_mirror(['parse', mirror_file]);
		assert.equal(native.status, 2, `native: ${native.stderr}`);
		assert.equal(
			mirror.status,
			2,
			`cli.js parsed undecodable bytes: ${mirror.stdout.slice(0, 200)}`
		);
		assert.equal(mirror.stdout, '');
		assert.match(native.stderr, /stream did not contain valid UTF-8/);
	});

	for (const [command, code] of [
		['format', 2],
		['parse', 2]
	] as Array<[string, number]>) {
		it(`${command} --stdin refuses on both, with the same message and exit ${code}`, () => {
			const args = [command, '--stdin', '--parser', 'ts'];
			const native = run_native(args, bad_bytes);
			const mirror = run_mirror(args, bad_bytes);
			assert.equal(native.status, code, `native: ${native.stderr}`);
			assert.equal(mirror.status, native.status, `cli.js: ${mirror.stderr || mirror.stdout}`);
			assert.equal(mirror.stderr, native.stderr, 'the two bins must word this refusal alike');
			assert.match(native.stderr, /Error reading from stdin: stream did not contain valid UTF-8/);
		});
	}
});

/**
 * Run `args` through both bins and assert they reach the same verdict: the native CLI
 * agrees with the row (`accepted`), `cli.js` agrees with the native CLI, and a refusal
 * is worded identically.
 *
 * The two suites below differ only in the rows they feed this — the repeated-option
 * table and the `--jobs` table — and both want the same three assertions in the same
 * order, including the diagnostic that names which bin went the other way. Stated once
 * so a fourth assertion (or a better message) cannot land on one table and miss the
 * other. `accepted` is checked against the NATIVE bin first: a row that disagrees with
 * argh is a stale row, and blaming the mirror for it would send the next reader to the
 * wrong file.
 */
function assert_verdict_parity(args: Array<string>, accepted: boolean): void {
	const native = run_native(args);
	const mirror = run_mirror(args);
	assert.equal(native.status, accepted ? 0 : 2, `native disagrees with the row: ${native.stderr}`);
	assert.equal(
		mirror.status,
		native.status,
		`cli.js ${mirror.status === 0 ? 'accepted' : 'refused'} what the native CLI did not: ${mirror.stderr || native.stderr}`
	);
	if (native.status !== 0) {
		assert.equal(mirror.stderr, native.stderr, 'the two bins must word this refusal alike');
	}
}

// Repeated value-taking options. argh refuses a second `--content`/`--parser`/
// `--source-type`/`--jobs` ("duplicate values provided", exit 2), and `cli.js`,
// parsing by argh's grammar, refuses the same way — the
// `--jobs` grammar's sibling, and the sharper half: an unrefused
// `--parser ts --parser css` does not merely pick, it formats the input under
// a grammar the same invocation named against. The verdict and a refusal's words
// are both pinned, and the
// SWITCHES ride along as the control: argh counts a repeated `--check` without
// complaint, which is what taking the last already means, so those must NOT be
// refused by either bin.
describe('repeated-option parity: both CLIs refuse a second value, and neither refuses a second switch', () => {
	const repeated: Array<{ args: Array<string>; refused: boolean; why: string }> = [
		{
			args: ['format', '--content', 'x', '--parser', 'ts', '--content', 'y'],
			refused: true,
			why: 'a second --content silently formatted the LAST one'
		},
		{
			args: ['format', '--content', 'x', '--parser', 'ts', '--parser', 'css'],
			refused: true,
			why: 'a second --parser formatted TS input as CSS'
		},
		{
			args: [
				'format',
				'--content',
				'x',
				'--parser',
				'ts',
				'--source-type',
				'module',
				'--source-type',
				'script'
			],
			refused: true,
			why: 'a second --source-type'
		},
		{
			args: ['format', '--list', '--jobs', '2', '--jobs', '3', '.'],
			refused: true,
			why: 'a second --jobs'
		},
		{
			args: ['parse', '--content', 'x', '--parser', 'ts', '--content', 'y'],
			refused: true,
			why: 'the same rule on the other command'
		},
		// The controls. Both must come out CLEAN, so each is an invocation whose
		// single-switch form exits 0 — a repeated `--check` would exit 1 on
		// changed input and prove nothing about the repetition.
		{
			args: ['format', '--list', '--list', empty_dir],
			refused: false,
			why: 'a repeated switch is fine (argh counts it)'
		},
		{
			args: ['parse', '--content', 'x', '--parser', 'ts', '--pretty', '--pretty'],
			refused: false,
			why: 'the same, on parse'
		}
	];

	for (const { args, refused, why } of repeated) {
		it(`${args.join(' ')} is ${refused ? 'refused' : 'accepted'} by both (${why})`, () => {
			// A refusal is exit 2 (an argument error on both sides); acceptance is
			// a clean 0, which is why the controls are invocations that do no work.
			assert_verdict_parity(args, !refused);
		});
	}
});

// `--jobs` is the one flag whose accepted SET is stated twice: argh parses it as
// a Rust `usize`, `cli.js` restates `usize::from_str` by hand (`usize_from_str`).
// So the verdict is pinned — a value one bin runs and the other refuses is the
// drift, and both edges of `usize` are the ones a restatement misses — and so are
// a refusal's words, which the restatement carries from `ParseIntError`. `--list`
// is the probe because it returns before the pool is ever sized: an accepted value
// does no work and a refused one is an argument error, so the exit code is a clean
// yes/no.
describe('--jobs parity: both CLIs accept exactly what a Rust usize accepts', () => {
	const rows: Array<{ value: string; accepted: boolean; why: string }> = [
		{ value: '2', accepted: true, why: 'an ordinary count' },
		{ value: '0', accepted: true, why: 'each pool floors it at 1 itself' },
		{ value: '007', accepted: true, why: 'leading zeros' },
		{ value: '+5', accepted: true, why: "Rust's FromStr takes a leading +" },
		{ value: '18446744073709551615', accepted: true, why: 'usize::MAX' },
		{ value: '18446744073709551616', accepted: false, why: 'one past usize::MAX' },
		{ value: '-1', accepted: false, why: 'negative' },
		{ value: '5.0', accepted: false, why: 'not an integer' },
		{ value: '5e3', accepted: false, why: 'exponent notation' },
		{ value: '0x5', accepted: false, why: 'hex' },
		{ value: ' 5', accepted: false, why: 'leading space' },
		{ value: '', accepted: false, why: 'empty' }
	];

	for (const { value, accepted, why } of rows) {
		it(`--jobs ${JSON.stringify(value)} is ${accepted ? 'accepted' : 'refused'} by both (${why})`, () => {
			assert_verdict_parity(['format', '--jobs', value, '--check', jobs_dir], accepted);
		});
	}
});

/** Whether `bin.cjs` replaces this runtime's process with the binary (its `execve_throws`). */
const runtime_execs = (() => {
	if (!posix || typeof process.execve !== 'function') return false;
	const [major, minor] = process.versions.node.split('.').map(Number);
	return major! > 26 || (major === 26 && minor! >= 1);
})();

// The degraded-binary paths, posix-only (see the staging comment): a binary
// that exists but can't run, and one that dies by signal — through the exec a runtime
// that has it takes, and through the spawn every other one does.
for (const { route, execs, node_args } of [
	{ route: 'as the runtime dispatches', execs: runtime_execs, node_args: [] },
	{
		route: 'spawned',
		execs: false,
		node_args: ['--import', 'data:text/javascript,delete process.execve']
	}
]) {
	const run_staged = (root: string, args: Array<string>) =>
		spawnSync(
			process.execPath,
			[...node_args, join(root, 'node_modules', '@fuzdev', 'tsv', 'bin.cjs'), ...args],
			{ encoding: 'utf-8' }
		);

	describe(`cli (bin.cjs): degraded-binary paths, ${route}`, { skip: !posix }, () => {
		// The exact failure the publish-side chmod guards (a mode lost in
		// transit): the run still succeeds, loudly, through the JS mirror.
		it('a present-but-unrunnable binary warns and falls back to the JS mirror', () => {
			const result = run_staged(staged_bad_mode, [
				'format',
				'--content',
				'const   x=1',
				'--parser',
				'ts'
			]);
			assert.equal(result.status, 0, result.stderr);
			assert.equal(result.stdout, 'const x = 1;\n');
			assert.match(result.stderr, /could not run its native CLI/);
			assert.match(result.stderr, /falling back to the JS CLI/);
		});

		it('runs the binary in this process exactly where it execs', () => {
			const result = run_staged(staged_pid, []);
			assert.equal(result.status, 0, result.stderr);
			assert.equal(result.stdout.trim() === String(result.pid), execs);
		});

		// The README-promised signal contract: the dispatcher's own exit status reports
		// the binary's signal death instead of a plain exit code.
		it('dies by the signal the binary died by', () => {
			const result = run_staged(staged_signal, ['help']);
			assert.equal(
				result.signal,
				'SIGTERM',
				`expected signal death, got status=${result.status} stderr=${result.stderr}`
			);
		});

		// A re-raise that would not end the dispatcher: SIGUSR1 starts Node's inspector
		// (a debugger port) instead of killing the process, which then fell off the end
		// and exited 0 as if the child had succeeded. It is reported as the shell spells
		// a signal death, 128 + its number, and never re-raised. An exec'd binary has no
		// dispatcher left to ask, and simply dies by it.
		it('never reports a SIGUSR1 death as success', () => {
			const result = run_staged(staged_signal_usr1, ['help']);
			if (execs) {
				assert.equal(result.signal, 'SIGUSR1', `status=${result.status} stderr=${result.stderr}`);
			} else {
				assert.equal(
					result.status,
					128 + os_constants.signals.SIGUSR1,
					`signal=${result.signal} stderr=${result.stderr}`
				);
			}
			assert.doesNotMatch(result.stderr, /Debugger listening/);
		});
	});
}

// Discovery parity — the shared scenario table runs through BOTH bin entries
// (see `scripts/discovery_parity_suite.ts`). Through bin.cjs it exercises the
// native CLI's own discovery via the shim — the real `npx tsv` path, proving
// the dispatcher preserves cwd/argv/stdio over the whole table. Through
// cli.js directly it stays the table's third consumer: the JS loop over the
// NATIVE `IgnoreStack` (the `#[napi]` twin — the fallback path), so the
// addon's discovery verdicts can't drift from the wasm binding's or the
// native CLI's.
register_discovery_parity_suite(
	'discovery parity (bin.cjs): the native CLI via the shim',
	bin_path
);
register_discovery_parity_suite('discovery parity (cli.js): the native IgnoreStack', cli_path);

// `tsv strip` through the bin (the native binary) and through the cli.js mirror over the
// native engine, each held to the shared rows; then the two held to each other byte for
// byte, stdout and stderr both — a refusal's and a parse error's text included.
register_strip_cli_suite('bin.cjs (the native CLI)', (args, stdin, cwd) =>
	spawnSync(process.execPath, [bin_path, ...args], { encoding: 'utf-8', input: stdin, cwd })
);
register_strip_cli_suite('cli.js (the mirror, native engine)', (args, stdin, cwd) =>
	run_mirror(args, stdin, cwd)
);

describe('dialect parity: the native CLI and cli.js read a path in the same language', () => {
	const source = 'f(a < (x | y), c > (d));\n';
	for (const name of [
		'a.js',
		'a.mjs',
		'a.cjs',
		'a.svelte.js',
		'a.JS',
		'a.ts',
		'a.mts',
		'a.cts',
		'a.svelte.ts',
		'a.TS'
	]) {
		it(name, () => {
			const dir = mkdtempSync(join(tmpdir(), 'tsv-dialect-parity-'));
			try {
				const file_path = join(dir, name);
				const is_js = /\.[cm]?js$/i.test(name);
				for (const run of [run_native, run_mirror]) {
					writeFileSync(file_path, source);
					const parsed = run(['parse', file_path]);
					assert.equal(parsed.status, 0, parsed.stderr);
					assert.equal(
						JSON.parse(parsed.stdout).body[0].expression.arguments.length,
						is_js ? 2 : 1
					);
					assert.equal(run(['format', file_path]).status, 0);
					assert.equal(
						readFileSync(file_path, 'utf8'),
						is_js ? 'f(a < (x | y), c > d);\n' : 'f(a<x | y, c>(d));\n'
					);
				}
			} finally {
				rmSync(dir, { recursive: true, force: true });
			}
		});
	}
});

describe('strip parity: the native CLI and cli.js answer every strip row alike', () => {
	for (const row of STRIP_CLI_ROWS) {
		it(row.name, () => {
			const dir = mkdtempSync(join(tmpdir(), 'tsv-strip-parity-'));
			try {
				const file_path = join(dir, row.file_name ?? 'a.ts');
				if (row.file !== undefined) writeFileSync(file_path, row.file);
				const args = row.args.map((arg) => (arg === 'FILE' ? file_path : arg));
				const native = run_native(args, row.stdin, dir);
				const mirror = run_mirror(args, row.stdin, dir);
				assert.equal(native.status, row.status, `native stderr: ${native.stderr}`);
				assert.equal(mirror.status, native.status, `cli.js stderr: ${mirror.stderr}`);
				assert.equal(mirror.stdout, native.stdout);
				if (row.os_words) {
					// the shared prefix, up to the OS's own words for the failure
					assert.ok(row.stderr_starts !== undefined && mirror.stderr.startsWith(row.stderr_starts));
				} else {
					assert.equal(mirror.stderr, native.stderr);
				}
			} finally {
				rmSync(dir, { recursive: true, force: true });
			}
		});
	}
});
