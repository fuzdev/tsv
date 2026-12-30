/**
 * Node.js tests for the built npm packages (@fuzdev/tsv-format-wasm,
 * @fuzdev/tsv-parse-wasm, and @fuzdev/tsv-wasm).
 *
 * Verifies the wasm-pack web target + patch_npm_package.ts wrapper works
 * correctly when imported as ESM in Node.js: the auto-init node entry
 * (index.js), the guarded browser entry (browser.js), the package.json
 * exports/files wiring, the bundled `locations.js` helper, the shared
 * discovery-parity suite over `IgnoreStack`, and (for the `all` variant) the
 * `tsv` bin.
 *
 * Runs under Node (not Deno) on purpose — it validates the package in the
 * runtime consumers use. Node's native type stripping executes the `.ts`
 * directly (requires Node >= 22.18; erasable syntax only).
 *
 * Usage: PKG_DIR=<pkg-dir> node --test scripts/test_npm.ts
 *
 * Examples:
 *   PKG_DIR=crates/tsv_wasm/pkg/format/npm node --test scripts/test_npm.ts
 *   PKG_DIR=crates/tsv_wasm/pkg/parse/npm node --test scripts/test_npm.ts
 *   PKG_DIR=crates/tsv_wasm/pkg/all/npm node --test scripts/test_npm.ts
 *
 * Prerequisites: npm run build:npm:format (or build:npm:parse / build:npm:all)
 */

import { after, describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import {
	chmodSync,
	cpSync,
	existsSync,
	linkSync,
	mkdirSync,
	mkdtempSync,
	openSync,
	readdirSync,
	readFileSync,
	realpathSync,
	rmSync,
	symlinkSync,
	unlinkSync,
	writeFileSync
} from 'node:fs';
import { availableParallelism, tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { isDeepStrictEqual } from 'node:util';
import { Worker } from 'node:worker_threads';

import { crash_text, is_tsv_crash } from '../benches/js/lib/divergence/panic_errors.ts';
import { literal_values_replacer } from '../benches/js/lib/js_values.ts';
import { facade_files } from './npm_facade.ts';
import { THIRD_PARTY_NOTICE } from './npm_metadata.ts';
import { assert_staged_fresh, wasm_package_checks } from './check_staged_freshness.ts';
import { register_discovery_parity_suite } from './discovery_parity_suite.ts';
import { register_dts_specifier_test } from './dts_specifiers.ts';
import { assert_dialect_axis, register_facade_surface_suite } from './facade_surface_suite.ts';
import { loc_key_order } from './loc_key_order.ts';
import { register_imports_api_suite } from './imports_suite.ts';
import { register_strip_api_suite, register_strip_cli_suite } from './strip_suite.ts';
import {
	LONE_CR_REFUSAL,
	LONE_CR_TAG_COMMENT,
	ok_ast,
	ok_code,
	register_parse_failure_suite
} from './parse_failure_suite.ts';

const pkg_dir = process.env.PKG_DIR;
if (!pkg_dir) {
	console.error('Usage: PKG_DIR=<pkg-dir> node --test scripts/test_npm.ts');
	console.error('Example: PKG_DIR=crates/tsv_wasm/pkg/format/npm node --test scripts/test_npm.ts');
	process.exit(1);
}

const variant = /\/(format|parse|all)\/npm\/?$/.exec(pkg_dir)?.[1] as
	'format' | 'parse' | 'all' | undefined;
if (!variant) {
	console.error(`PKG_DIR must end in /(format|parse|all)/npm — got ${pkg_dir}`);
	process.exit(1);
}
const has_format = variant !== 'parse';
const has_parse = variant !== 'format';
/** Windows has no `sh`, and no `| head`; the pipe-behavior rows below are
 * posix-only by nature rather than by omission. */
const posix = process.platform !== 'win32';

/**
 * Deliberately a SECOND copy of `scripts/patch_npm_package.ts`'s map, not an
 * import of it: the patcher writes these names into the built package.json and
 * the `has the right name` test grades that write, which an import would turn
 * into a tautology. Double entry — the two must agree, and a publish under a
 * name nobody meant is what disagreeing costs.
 */
const PKG_NAMES = {
	format: '@fuzdev/tsv-format-wasm',
	parse: '@fuzdev/tsv-parse-wasm',
	all: '@fuzdev/tsv-wasm'
};

// A stale staged package silently green-tests OLD code — the trap the bench
// `:run` tasks already guard against, reached here through `test:npm:*:run`
// (the incident was the napi sibling: a pre-fix native binary sat staged in
// crates/tsv_napi/pkg and its `:run` task would have tested it without a
// word). The build-first tasks pass this for free.
await assert_staged_fresh(wasm_package_checks(variant, pkg_dir));

const node_entry = await import(`../${pkg_dir}/index.js`);
/**
 * The parse family's entry under Node: the `./parse` subpath's `parse.js`, which shares the
 * root's instance (`node_init.js`). The format-only package has none, and its rows that read
 * a parser skip there; `parse_entry` is then the root, which holds no parser either.
 */
const parse_entry = has_parse ? await import(`../${pkg_dir}/parse.js`) : node_entry;
/** Every export of the package's Node entries, the root's and `./parse`'s, as one table. */
const node_entries = { ...node_entry, ...parse_entry };

/**
 * Repo root — `PKG_DIR` is repo-relative, and this file lives in `scripts/`.
 * Derived from `import.meta.url` rather than `import.meta.dirname`: the latter is
 * `string | undefined` (undefined for a non-file module), so it does not typecheck
 * without an assertion that would claim more than the runtime guarantees.
 */
const repo_root = dirname(dirname(fileURLToPath(import.meta.url)));

/** Structural equality for plain wire JSON (no cycles, no undefined-vs-missing nuance). */
const deep_equal_json = (a: unknown, b: unknown): boolean =>
	JSON.stringify(a) === JSON.stringify(b);

/** The shadow stack a staged small-stack package runs on: an eighth of the shipped 1 MiB,
 * which an ordinary file fits and the depth-limit-accepted deep file of the trap tests
 * does not. The margin moves with frame sizes: when frames shrink enough that the deep
 * file formats here, the trap tests fail, and the cut goes deeper. */
const SMALL_SHADOW_STACK = 128 << 10;

/**
 * `wasm` with its shadow stack cut to `size` bytes: the initial value of
 * `__stack_pointer` — the module's first global, a mutable `i32` initialized by one
 * `i32.const` (wasm-ld's layout, which places the stack at the bottom of linear memory
 * and the pointer at its top) — rewritten, the global section's length re-encoded
 * around it. The stack grows down from that value, so a call deeper than `size` bytes
 * walks off address 0 and traps (`memory access out of bounds`) exactly as one past the
 * shipped stack does, only sooner. Throws on any other layout rather than guess.
 */
function shrink_shadow_stack(wasm: Uint8Array, size: number): Uint8Array {
	const read_leb = (at: number, signed: boolean): [number, number] => {
		let value = 0;
		let shift = 0;
		let byte: number;
		do {
			byte = wasm[at++];
			value |= (byte & 0x7f) << shift;
			shift += 7;
		} while (byte & 0x80);
		if (signed && shift < 32 && byte & 0x40) value |= -1 << shift;
		return [signed ? value : value >>> 0, at];
	};
	const leb = (value: number, signed: boolean): Array<number> => {
		const out = [];
		for (;;) {
			let byte = value & 0x7f;
			value = signed ? value >> 7 : value >>> 7;
			const done = signed
				? (value === 0 && !(byte & 0x40)) || (value === -1 && byte & 0x40)
				: value === 0;
			if (!done) byte |= 0x80;
			out.push(byte);
			if (done) return out;
		}
	};
	let at = 8; // past the magic and version
	while (at < wasm.length) {
		const id = wasm[at];
		const [length, body] = read_leb(at + 1, false);
		if (id === 6) {
			const [, first] = read_leb(body, false); // the global count
			// `i32`, `mut`, `i32.const`
			if (wasm[first] !== 0x7f || wasm[first + 1] !== 1 || wasm[first + 2] !== 0x41) {
				throw new Error('the first global is not a mutable i32 stack pointer');
			}
			const [, after] = read_leb(first + 3, true);
			const value = leb(size, true);
			const section_length = first + 3 - body + value.length + (body + length - after);
			const parts = [
				wasm.subarray(0, at),
				Uint8Array.from([6, ...leb(section_length, false)]),
				wasm.subarray(body, first + 3),
				Uint8Array.from(value),
				wasm.subarray(after)
			];
			const out = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0));
			let offset = 0;
			for (const part of parts) {
				out.set(part, offset);
				offset += part.length;
			}
			return out;
		}
		at = body + length;
	}
	throw new Error('the module has no global section');
}

/** A copy of the package at `pkg` (repo-relative) in a fresh temp directory, its WASM
 * module's shadow stack cut to `SMALL_SHADOW_STACK` (`shrink_shadow_stack`) — the
 * deterministic trap the recovery tests need, since no input the depth limits accept traps
 * the shipped stack. The caller removes the directory. */
function stage_small_stack_package(pkg: string): string {
	const staged = mkdtempSync(join(tmpdir(), 'tsv-small-stack-'));
	cpSync(join(repo_root, pkg), staged, { recursive: true });
	const wasm = join(staged, 'tsv_wasm_bg.wasm');
	writeFileSync(wasm, shrink_shadow_stack(readFileSync(wasm), SMALL_SHADOW_STACK));
	return staged;
}

describe(`package metadata: ${pkg_dir}`, () => {
	const pkg = JSON.parse(
		readFileSync(new URL(`../${pkg_dir}/package.json`, import.meta.url), 'utf-8')
	);

	it('has the right name', () => {
		assert.equal(pkg.name, PKG_NAMES[variant]);
	});

	// Walks the whole map rather than a fixed key list: conditions nest (the `.`
	// subpath resolves `types` inside each of `node`/`default`, since the two
	// entries do not export the same names), and a hard-coded set of keys would
	// have silently stopped visiting anything the day it did.
	it('exports map points at files that exist', () => {
		const seen: Array<string> = [];
		const walk = (node: unknown, path: string): void => {
			if (typeof node === 'string') {
				seen.push(path);
				assert.ok(
					existsSync(new URL(`../${pkg_dir}/${node}`, import.meta.url)),
					`exports${path} → ${node} does not exist`
				);
				return;
			}
			assert.ok(node && typeof node === 'object', `exports${path} is neither a path nor a map`);
			for (const [key, value] of Object.entries(node as Record<string, unknown>)) {
				walk(value, `${path}[${JSON.stringify(key)}]`);
			}
		};
		walk(pkg.exports, '');
		// every entry must resolve to SOMETHING typed and something runnable
		assert.ok(
			seen.some((p) => p.includes('"types"')),
			'no types condition in the exports map'
		);
		assert.ok(seen.length >= 5, `exports map looks truncated: only ${seen.length} targets`);
	});

	register_dts_specifier_test(join(repo_root, pkg_dir));

	it('every files[] entry exists', () => {
		for (const rel of pkg.files) {
			assert.ok(
				existsSync(new URL(`../${pkg_dir}/${rel}`, import.meta.url)),
				`files entry ${rel} does not exist`
			);
		}
	});

	// The bundle compiles in the WHATWG entity table, whose license requires its notice in
	// every binary distribution (`THIRD_PARTY_NOTICE`): declared, present, and verbatim.
	it('ships the third-party NOTICE, verbatim', () => {
		assert.ok(pkg.files.includes(THIRD_PARTY_NOTICE.published), 'files declares the NOTICE');
		assert.equal(
			readFileSync(
				new URL(`../${pkg_dir}/${THIRD_PARTY_NOTICE.published}`, import.meta.url),
				'utf8'
			),
			readFileSync(new URL(`../${THIRD_PARTY_NOTICE.source}`, import.meta.url), 'utf8')
		);
	});

	it('the auto-init is marked side-effectful (it survives tree-shaking)', () => {
		// the parse-capable variants initialize in `node_init.js`, which both Node entries import
		assert.deepEqual(
			pkg.sideEffects,
			has_parse ? ['./index.js', './node_init.js'] : ['./index.js']
		);
	});

	// The facade's parts: the shared one (`api.js` — the options reader + the format family —
	// and the error type) in every variant, the format declarations where formatting ships,
	// and the parse half — `api_parse.js`, the `locations.js` helper it imports, and the AST
	// types — only where parsing ships.
	it('every variant ships its part of the facade, verbatim', () => {
		for (const { published, source } of facade_files({
			format: has_format,
			parse: has_parse,
			strip: variant === 'all',
			imports: variant === 'all'
		})) {
			assert.ok(pkg.files.includes(published), published);
			assert.equal(
				readFileSync(new URL(`../${pkg_dir}/${published}`, import.meta.url), 'utf8'),
				readFileSync(new URL(`../${source}`, import.meta.url), 'utf8'),
				`${published} is the shared source`
			);
		}
	});

	it('only parse-capable variants ship the parse facade', () => {
		for (const file of ['api_parse.js', 'facade_parse.d.ts']) {
			assert.equal(pkg.files.includes(file), has_parse, file);
		}
		assert.equal(pkg.files.includes('facade_format.d.ts'), has_format, 'facade_format.d.ts');
		if (!has_parse) {
			assert.equal(pkg.files.includes('locations.js'), false);
			const entries = ['index.js', 'browser.js'].map((f) =>
				readFileSync(new URL(`../${pkg_dir}/${f}`, import.meta.url), 'utf8')
			);
			for (const text of entries) {
				assert.doesNotMatch(text, /api_parse|locations/, 'the format-only entries load neither');
			}
		}
	});

	it('only the umbrella ships the imports facade', () => {
		const has_imports_facade = variant === 'all';
		for (const file of ['api_imports.js', 'facade_imports.d.ts']) {
			assert.equal(pkg.files.includes(file), has_imports_facade, file);
		}
		if (!has_imports_facade) {
			for (const f of ['index.js', 'browser.js', 'index.d.ts', 'browser.d.ts']) {
				const text = readFileSync(new URL(`../${pkg_dir}/${f}`, import.meta.url), 'utf8');
				assert.doesNotMatch(text, /api_imports|facade_imports|parse_imports_/, f);
			}
		}
	});

	it('only the umbrella ships the strip facade', () => {
		const has_strip_facade = variant === 'all';
		for (const file of ['api_strip.js', 'facade_strip.d.ts']) {
			assert.equal(pkg.files.includes(file), has_strip_facade, file);
		}
		if (!has_strip_facade) {
			for (const f of ['index.js', 'browser.js', 'index.d.ts', 'browser.d.ts']) {
				const text = readFileSync(new URL(`../${pkg_dir}/${f}`, import.meta.url), 'utf8');
				assert.doesNotMatch(text, /api_strip|facade_strip|strip_typescript/, f);
			}
		}
	});

	// The facade's declarations type the ENTRIES' re-exports, not the `.js` modules they
	// sit beside, so none may share a basename with one: under a resolver that ignores
	// `exports` (`node10`), `api.d.ts` beside `api.js` would type a deep import of `api.js`
	// as the published functions, which it does not export.
	it('no facade declaration is named for a facade module', () => {
		for (const file of ['api.d.ts', 'api_parse.d.ts', 'api_strip.d.ts', 'api_imports.d.ts']) {
			assert.equal(pkg.files.includes(file), false, file);
		}
	});

	it('all variant ships the tsv bin', { skip: variant !== 'all' }, () => {
		assert.deepEqual(pkg.bin, { tsv: 'cli.js' });
		assert.ok(pkg.files.includes('cli.js'));
	});

	// The other half of the one-source claim `scripts/test_napi_npm.ts` pins
	// from its side. Together they make the two packages' bins byte-identical
	// transitively, which is what lets cli.js branch on its engine at runtime
	// instead of being forked per package.
	it('ships the shared cli.js verbatim', { skip: variant !== 'all' }, () => {
		assert.equal(
			readFileSync(new URL(`../${pkg_dir}/cli.js`, import.meta.url), 'utf-8'),
			readFileSync(new URL('../crates/tsv_wasm/npm/cli.js', import.meta.url), 'utf-8'),
			'the packaged cli.js differs from crates/tsv_wasm/npm/cli.js'
		);
	});

	it('subset variants ship no bin', { skip: variant === 'all' }, () => {
		assert.equal(pkg.bin, undefined);
	});

	it('exports the ./worker subpath (the no-auto-init entry, reachable from Node)', () => {
		assert.deepEqual(pkg.exports['./worker'], {
			types: './browser.d.ts',
			default: './worker.js'
		});
		assert.ok(pkg.files.includes('worker.js'));
	});

	// The parse family is its own entry, whose static graph holds the tape decoder: the Node
	// condition initializes at import (`node_init.js`, shared with the root), the rest takes the
	// root's `init()` (`lazy.js`'s flag). One declaration file serves both.
	it('exports the ./parse subpath where parsing ships', () => {
		assert.deepEqual(
			pkg.exports['./parse'],
			has_parse
				? {
						node: { types: './parse.d.ts', default: './parse.js' },
						default: { types: './parse.d.ts', default: './parse_browser.js' }
					}
				: undefined
		);
		for (const file of ['parse.js', 'parse_browser.js', 'parse.d.ts', 'node_init.js', 'lazy.js']) {
			assert.equal(pkg.files.includes(file), has_parse, file);
		}
	});

	// What the split buys: a root that formats loads no parse code — no parse facade, no
	// decoder, no reconstruction helper — at either condition. The parse-only root IS a parser,
	// so it re-exports the `./parse` entry whole.
	it('a root that formats loads no parse code', { skip: !has_parse }, () => {
		for (const f of ['index.js', 'browser.js', 'index.d.ts', 'browser.d.ts']) {
			const text = readFileSync(new URL(`../${pkg_dir}/${f}`, import.meta.url), 'utf8');
			if (has_format) {
				assert.doesNotMatch(text, /api_parse|tape_|locations|tsv_ast|parse\.js|parse_browser/, f);
			} else {
				assert.match(text, /export \* from '\.\/parse(_browser)?\.js';/, f);
			}
		}
		// the decoder is reached through the parse entries alone
		for (const f of ['parse.js', 'parse_browser.js']) {
			const text = readFileSync(new URL(`../${pkg_dir}/${f}`, import.meta.url), 'utf8');
			assert.match(text, /from '\.\/tape_engine\.js'/, f);
		}
	});

	it('exports the ./locations subpath where the helper ships', () => {
		assert.deepEqual(
			pkg.exports['./locations'],
			has_parse ? { types: './locations.d.ts', default: './locations.js' } : undefined
		);
	});

	// The two entries do NOT have the same exports — only the Node one compiles
	// at import, so only it has `wasm_module` — so `types` nests inside each
	// condition. A hoisted `types` would hand the browser build a declaration
	// for an export `browser.js` does not have: a bundler build error the
	// compiler waved through.
	it('types resolve per condition, and only the node entry declares wasm_module', () => {
		assert.deepEqual(pkg.exports['.'], {
			node: { types: './index.d.ts', default: './index.js' },
			default: { types: './browser.d.ts', default: './browser.js' }
		});
		assert.ok(pkg.files.includes('browser.d.ts'));
		const index_dts = readFileSync(new URL(`../${pkg_dir}/index.d.ts`, import.meta.url), 'utf-8');
		const browser_dts = readFileSync(
			new URL(`../${pkg_dir}/browser.d.ts`, import.meta.url),
			'utf-8'
		);
		assert.match(index_dts, /export declare const wasm_module: WebAssembly\.Module;/);
		assert.ok(
			!browser_dts.includes('wasm_module'),
			'browser.d.ts must not declare wasm_module — browser.js has no such export'
		);
	});
});

describe(`node entry (index.js): ${pkg_dir}`, () => {
	// Past the facade, a caller holds the wasm-bindgen module itself (initialized by
	// `index.js`'s import above — one module instance per URL). Its `source_type` and
	// `dialect` are read off a `JsValue`, so a value that is not a string is refused by its kind,
	// never coerced to `''` (`invalid sourceType ''`) or thrown from inside the glue.
	it('raw module: a wrong-typed source_type or dialect is named, never coerced', async () => {
		const raw = await import(`../${pkg_dir}/tsv_wasm.js`);
		const raw_typescript: (source: string, source_type?: unknown, dialect?: unknown) => unknown =
			has_format ? raw.format_typescript : raw.parse_tape_typescript;
		for (const [value, kind] of [
			[1, 'a number'],
			[true, 'a boolean'],
			[{}, 'an object'],
			[['script'], 'an array']
		] as const) {
			assert.throws(
				() => raw_typescript('x;', value),
				(e: unknown) =>
					e instanceof Error &&
					e.message === `invalid sourceType: expected a string ('script' or 'module'), got ${kind}`,
				String(value)
			);
			assert.throws(
				() => raw_typescript('x;', undefined, value),
				(e: unknown) =>
					e instanceof Error &&
					e.message === `invalid dialect: expected a string ('js' or 'ts'), got ${kind}`,
				String(value)
			);
		}
		// unset stays unset, and a string still decodes by value
		raw_typescript('x;');
		raw_typescript('x;', null);
		raw_typescript('x;', 'script');
		assert.throws(
			() => raw_typescript('x;', ''),
			(e: unknown) =>
				e instanceof Error && e.message === "invalid sourceType '' (expected 'script' or 'module')"
		);
		raw_typescript('x;', undefined, 'js');
		raw_typescript('x;', null, null);
		assert.throws(
			() => raw_typescript('x;', undefined, 'JS'),
			(e: unknown) =>
				e instanceof Error && e.message === "invalid dialect 'JS' (expected 'js' or 'ts')"
		);
	});

	it('format_typescript formats', { skip: !has_format }, () => {
		assert.equal(ok_code(node_entry.format_typescript('const   x=1')), 'const x = 1;\n');
	});

	it('format_css formats', { skip: !has_format }, () => {
		assert.equal(ok_code(node_entry.format_css('a{color:red}')), 'a {\n\tcolor: red;\n}\n');
	});

	it('format_svelte formats', { skip: !has_format }, () => {
		assert.equal(ok_code(node_entry.format_svelte('<div   >x</div   >')), '<div>x</div>\n');
	});

	it('formatting is idempotent', { skip: !has_format }, () => {
		const once = ok_code(
			node_entry.format_svelte('<script>const   x=1</script>\n\n<div>{x}</div>')
		);
		assert.equal(ok_code(node_entry.format_svelte(once)), once);
	});

	// The poisoning-trap recovery contract. A stack overflow is the one trap the
	// instance does not survive: `__stack_pointer` is a mutable global no trap
	// restores, so a call that dies deep in the engine leaves the shadow stack
	// pointer where it was — and `init_sync` short-circuits once initialized, so
	// `reinstantiate` (patched into the glue by patch_npm_package.ts) is the only
	// recovery. The depth limits keep every accepted input inside a default main
	// thread's stacks (docs/cli.md §The other surfaces), so the overflow is staged on
	// a smaller one: a child process with V8's stack cut to a sliver, where an
	// accepted deep input exhausts V8's native stack first. Four claims, in order:
	// that overflow is a `RangeError`, and each one strands the instance a little
	// further down its shadow stack, until a call traps as a `WebAssembly.RuntimeError`
	// (the two discriminants cli.js keys recovery on — an engine that stopped throwing
	// them would silently disable recovery); the poisoning is real (an ordinary input
	// now traps too); the hook clears it; and recovery is repeatable.
	it('reinstantiate recovers the instance after a poisoning trap', () => {
		const call = has_format ? 'format_typescript' : 'parse_typescript';
		const source = `
const tsv = await import(${JSON.stringify(pathToFileURL(join(repo_root, pkg_dir, 'index.js')).href)});
const deep = 'x = ' + '['.repeat(250) + '1' + ']'.repeat(250) + ';';
const healthy = () => tsv.${call}('const x = 1;');
const kinds = [];
const poison = () => {
	for (let i = 0; i < 64; i++) {
		try {
			tsv.${call}(deep);
			kinds.push('ok');
		} catch (error) {
			kinds.push(error.constructor.name);
			if (error instanceof WebAssembly.RuntimeError) return;
		}
	}
};
poison();
let poisoned;
try {
	healthy();
	poisoned = false;
} catch (error) {
	poisoned = error instanceof WebAssembly.RuntimeError;
}
tsv.reinstantiate();
const recovered = healthy().ok;
poison();
tsv.reinstantiate();
console.log(JSON.stringify({ kinds, poisoned, recovered, again: healthy().ok }));
`;
		const child = spawnSync(
			process.execPath,
			['--stack-size=100', '--input-type=module', '--eval', source],
			{ encoding: 'utf-8' }
		);
		assert.equal(child.status, 0, child.stderr);
		const report = JSON.parse(child.stdout);
		assert.equal(report.kinds[0], 'RangeError', `the overflow must be V8's: ${child.stdout}`);
		// each `poison()` ends in a trap: the first on the instance the overflows stranded,
		// the second on the reinstantiated one, which the same chain strands again
		assert.equal(
			report.kinds.filter((kind: string) => kind === 'RuntimeError').length,
			2,
			`each stranded instance must end in a trap: ${child.stdout}`
		);
		assert.equal(report.poisoned, true, 'the trap must poison the instance');
		assert.equal(report.recovered, true, 'the fresh instance must format/parse again');
		// one reinstantiation is not a fuse
		assert.equal(report.again, true);
	});

	// Handles are stamped with the instance generation they were minted under, so
	// a stale handle's `free()` is a no-op (its pointer belongs to a discarded
	// instance — freeing it into the live one would corrupt the allocator) while a
	// handle minted after the swap frees normally. The GC-callback half of the same
	// stamp can't be driven deterministically here; this pins the explicit path and
	// that a fresh handle is fully usable after any number of recoveries.
	it(
		'reinstantiate: a stale IgnoreStack throws on use, frees as a no-op; a fresh one works',
		{ skip: !has_format },
		() => {
			const stale = new node_entry.IgnoreStack();
			stale.push_gitignore('', 'build/\n');
			node_entry.reinstantiate();
			// its pointer names bytes in a discarded memory: a method must refuse
			// rather than read whatever the fresh instance put there
			assert.throws(() => stale.is_ignored('build/out.js', false), /reinstantiate\(\) discarded/);
			assert.throws(() => stale.push_formatignore('', 'x\n'), /reinstantiate\(\) discarded/);
			assert.doesNotThrow(() => stale.free());
			const fresh = new node_entry.IgnoreStack();
			fresh.push_gitignore('', 'build/\n');
			assert.equal(fresh.is_ignored('build/out.js', false), true);
			assert.doesNotThrow(() => fresh.free());
			assert.ok(ok_code(node_entry.format_typescript('const   x=1')));
		}
	);

	it('format options: sourceType switches the TypeScript parse goal', { skip: !has_format }, () => {
		// at the script goal `await` is an ordinary identifier, so it parses as an
		// arrow parameter (and prints parenthesized)
		assert.equal(
			ok_code(node_entry.format_typescript('await => 1;', { sourceType: 'script' })),
			'(await) => 1;\n'
		);
		// An EXPLICIT module goal reserves `await` — a set source type is exact.
		assert.equal(
			node_entry.format_typescript('await => 1;', { sourceType: 'module' }).error.kind,
			'parse'
		);
		// Unset, the module parse fails and the script retry formats it: a legacy
		// sloppy script formats without the caller naming a grammar.
		assert.equal(ok_code(node_entry.format_typescript('await => 1;')), '(await) => 1;\n');
		// A module-valid source is never reinterpreted (the retry only runs on failure).
		assert.equal(
			ok_code(node_entry.format_typescript('export const   x=1')),
			'export const x = 1;\n'
		);
		// Broken under BOTH grammars: `with` fails the module parse, the `import`
		// declaration fails the script retry — a goal gate, which settles the file as a
		// module — so the module's error is the reported one (line 2).
		assert.match(
			node_entry.format_typescript("import x from 'y';\nwith (a) {\n\tb;\n}\n").error.message,
			/The 'with' statement is not allowed in strict mode/
		);
	});

	it('options: the dialect switches the language a source is read in', () => {
		assert_dialect_axis({ ...node_entry, ...parse_entry });
	});

	// The bag's full refusal set is graded word for word over a fake engine
	// (`scripts/npm_api_test.ts`, gated in `check`), and every variant ships that facade
	// verbatim (asserted above). What is left to prove here is that the entries route
	// through it: one refusal per export family, and the forwarding idiom over the real
	// engine.
	it('format options: the entries route through the shared facade', { skip: !has_format }, () => {
		assert.throws(() => node_entry.format_typescript('x;', { sourceTpye: 'script' }), {
			name: 'TypeError',
			message: "unknown format option 'sourceTpye' (expected 'sourceType' or 'dialect')"
		});
		assert.throws(() => node_entry.format_svelte('<div>x</div>', { sourceType: 'module' }), {
			name: 'TypeError',
			message: "format option 'sourceType' is only supported for TypeScript"
		});
		// a supported key at `undefined` is its default, on a language that refuses a set
		// one too — what lets `npm/cli.js` hand one bag to whichever formatter
		assert.equal(
			ok_code(node_entry.format_svelte('<div   >x</div   >', { sourceType: undefined })),
			'<div>x</div>\n'
		);
		assert.equal(ok_code(node_entry.format_css('a{color:red}', null)), 'a {\n\tcolor: red;\n}\n');
	});

	// the node entry initializes at import, so both lifecycle calls are no-ops that hand
	// back nothing — never wasm-bindgen's own init output (the raw exports and memory)
	it('init and init_sync return nothing', async () => {
		assert.equal(await node_entry.init(), undefined);
		assert.equal(node_entry.init_sync(), undefined);
	});

	// export names and the lone-surrogate refusal, shared with the napi loader's suite
	register_facade_surface_suite(`index.js: ${pkg_dir}`, node_entry);

	it('format_* absent from the parse-only build', { skip: has_format }, () => {
		assert.equal(node_entry.format_typescript, undefined);
	});

	// the format-only build has no parser at all; the umbrella's is the `./parse` entry's alone
	it('parse_* absent from a root that formats', { skip: !has_format }, () => {
		assert.equal(node_entry.parse_typescript, undefined);
	});

	it('reconstruct_locations absent from a root that formats', { skip: !has_format }, () => {
		assert.equal(node_entry.reconstruct_locations, undefined);
		assert.equal(node_entry.create_locator, undefined);
	});

	// the parse-only root IS the `./parse` entry, re-exported whole: the same functions
	it('the parse-only root re-exports the ./parse entry', { skip: has_format }, () => {
		for (const [name, value] of Object.entries(parse_entry)) {
			assert.equal(node_entry[name], value, name);
		}
	});

	it('IgnoreStack absent from the parse-only build', { skip: has_format }, () => {
		assert.equal(node_entry.IgnoreStack, undefined);
	});

	// The discovery verdicts, called directly. The `all` package's `cli.js` drives them through
	// the discovery-parity table; the format-only package publishes them as its discovery API and
	// ships no CLI, so this is their one call there.
	it('IgnoreStack: the discovery verdicts', { skip: !has_format }, () => {
		const stack = new node_entry.IgnoreStack();
		stack.push_gitignore('', 'build/\nignored.ts\n');
		// an override layer can't re-include under an excluded directory (git's parent rule)
		stack.push_formatignore('', '!build/keep.ts\n');
		// a `.gitignore` governs this level, so every verdict here passes the heuristic off
		assert.equal(stack.is_ignored('build/x.ts', false), true);
		assert.equal(stack.is_ignored('build/keep.ts', false), true);
		assert.equal(stack.is_ignored('src/x.ts', false), false);
		assert.equal(stack.classify_dir('node_modules', false), 'prune');
		// the inert re-include is warned of, where a plain excluded directory is pruned quietly
		assert.equal(stack.classify_dir('build', false), 'prune_warn');
		assert.match(stack.shadow_warning('build', undefined), /re-include under it/);
		// `loose_root` is `string | null` optional: `null` names no root, as `undefined` does
		assert.equal(stack.shadow_warning('build', null), stack.shadow_warning('build', undefined));
		assert.equal(stack.classify_dir('src', false), 'descend');
		assert.equal(stack.should_format_file('src/app.ts'), true);
		assert.equal(stack.should_format_file('ignored.ts'), false);
		assert.equal(stack.should_format_file('notes.md'), false);
		stack.free();
		// the build-output heuristic acts only where no `.gitignore` governs the level
		const loose = new node_entry.IgnoreStack();
		assert.equal(loose.classify_dir('dist', true), 'prune');
		assert.equal(loose.classify_dir('dist', false), 'descend');
		assert.equal(loose.classify_dir('src', true), 'descend');
		loose.free();
		const plain = new node_entry.IgnoreStack();
		plain.push_gitignore('', 'build/\n');
		assert.equal(plain.classify_dir('build', false), 'prune');
		assert.equal(plain.shadow_warning('build', undefined), undefined);
		plain.free();
	});

	// each parser returns its language's root, and no JSON-wire export rides beside it
	it('parse_* return the root; no parse_*_json is published', { skip: !has_parse }, () => {
		for (const [language, source, root] of [
			['typescript', 'const x = 1;', 'Program'],
			['svelte', '<div>x</div>', 'Root'],
			['css', 'a { color: red }', 'StyleSheetFile']
		]) {
			const ast = ok_ast(parse_entry[`parse_${language}`](source));
			assert.equal(ast.type, root);
			assert.equal(parse_entry[`parse_${language}_json`], undefined);
		}
	});

	it('parse: the span-only wire by default, `loc` on request', { skip: !has_parse }, () => {
		const span_only = ok_ast(parse_entry.parse_typescript('const x = 1;'));
		const located = ok_ast(parse_entry.parse_typescript('const x = 1;', { locations: true }));
		assert.equal('loc' in span_only, false);
		assert.equal(typeof span_only.start, 'number');
		assert.deepEqual(located.loc, { start: { line: 1, column: 0 }, end: { line: 1, column: 12 } });
		// `{locations: false}` is the default spelled out
		assert.deepEqual(
			ok_ast(parse_entry.parse_typescript('const x = 1;', { locations: false })),
			span_only
		);
		// svelte's name_loc is a location field too
		const sv = '<div class="a">x</div>';
		assert.doesNotMatch(JSON.stringify(ok_ast(parse_entry.parse_svelte(sv))), /"name_loc"|"loc"/);
		assert.match(
			JSON.stringify(ok_ast(parse_entry.parse_svelte(sv, { locations: true }))),
			/"name_loc"/
		);
		// css carries none by default, and `loc` on every node on request
		assert.doesNotMatch(JSON.stringify(ok_ast(parse_entry.parse_css('a { color: red }'))), /"loc"/);
		assert.ok(
			ok_ast(parse_entry.parse_css('a { color: red }', { locations: true })).children[0].loc
		);
	});

	it("parse: regex and BigInt literals carry acorn's values", { skip: !has_parse }, () => {
		// acorn's in-memory values, which the JSON wire spells `{}` and digits: a `RegExp` of the
		// pattern and flags and a `bigint`, in the default parse, `{locations: true}` and a
		// Svelte `<script>` alike
		const values = (program: any): unknown[] =>
			program.body.map((statement: any) => statement.expression.right.value);
		const source = 'r = /a(b)/gu; b = 0x1_0n;';
		for (const options of [{}, { locations: true }]) {
			const [regex, big] = values(ok_ast(parse_entry.parse_typescript(source, options)));
			assert.equal(Object.prototype.toString.call(regex), '[object RegExp]');
			assert.equal((regex as RegExp).source, 'a(b)');
			assert.equal((regex as RegExp).flags, 'gu');
			assert.ok((regex as RegExp).test('xaby'));
			assert.equal(big, 16n);
			const [svelte_regex, svelte_big] = values(
				ok_ast(parse_entry.parse_svelte(`<script>${source}</script>`, options)).instance.content
			);
			assert.equal(String(svelte_regex), '/a(b)/gu');
			assert.equal(svelte_big, 16n);
		}
	});

	it('parse options: sourceType switches the TypeScript parse goal', { skip: !has_parse }, () => {
		const program = ok_ast(
			parse_entry.parse_typescript('var await = 1;', { sourceType: 'script' })
		);
		assert.equal(program.sourceType, 'script');
		// module goal (default and explicit) reserves `await`
		assert.equal(parse_entry.parse_typescript('var await = 1;').ok, false);
		assert.equal(
			parse_entry.parse_typescript('var await = 1;', { sourceType: 'module' }).ok,
			false
		);
		// sourceType composes with locations (it drives the parser, locations the view)
		const composed = ok_ast(
			parse_entry.parse_typescript('var await = 1;', {
				sourceType: 'script',
				locations: true
			})
		);
		assert.equal(composed.sourceType, 'script');
		assert.ok(composed.loc);
	});

	it('parse options: the entries route through the shared facade', { skip: !has_parse }, () => {
		assert.throws(() => parse_entry.parse_typescript('x;', { locatons: true }), {
			name: 'TypeError',
			message: "unknown parse option 'locatons' (expected 'locations', 'sourceType' or 'dialect')"
		});
		assert.throws(() => parse_entry.parse_svelte('<div>x</div>', { sourceType: 'module' }), {
			name: 'TypeError',
			message: "parse option 'sourceType' is only supported for TypeScript"
		});
		// the forwarding idiom over the real engine (`npm/cli.js` hands one bag to whichever
		// parser)
		assert.ok(ok_ast(parse_entry.parse_svelte('<div>x</div>', { sourceType: undefined })));
		assert.equal(ok_ast(parse_entry.parse_typescript('x;', null)).type, 'Program');
		// a non-string source is the facade's refusal, not the glue's (which would read
		// `42` as the empty document off Node)
		assert.throws(() => parse_entry.parse_typescript(42), {
			name: 'TypeError',
			message: 'parse source must be a string (got number)'
		});
	});
});

// The parse-failure contract (`scripts/parse_failure_suite.ts`) over the auto-init entry;
// the lazy entry runs the same table once initialized (the browser entry's block below).
register_parse_failure_suite(`index.js + parse.js: ${pkg_dir}`, node_entries);

// The type strip (`scripts/strip_suite.ts`) is the umbrella's alone: the subset packages
// build without the `strip` cargo feature, so they neither link the strip nor export it.
const has_strip = variant === 'all';
if (has_strip) register_strip_api_suite(`index.js + parse.js: ${pkg_dir}`, node_entries);

describe(`strip scope: ${pkg_dir}`, () => {
	it(`strip_typescript is ${has_strip ? 'exported' : 'absent'}`, () => {
		assert.equal(typeof node_entry.strip_typescript, has_strip ? 'function' : 'undefined');
	});
});

// The import records (`scripts/imports_suite.ts`) are the umbrella's alone too: the subsets
// build without the `imports` cargo feature.
const has_imports = variant === 'all';
if (has_imports) register_imports_api_suite(`index.js + parse.js: ${pkg_dir}`, node_entries);

describe(`imports scope: ${pkg_dir}`, () => {
	it(`parse_imports_* is ${has_imports ? 'exported' : 'absent'}`, () => {
		for (const name of ['parse_imports_typescript', 'parse_imports_svelte']) {
			assert.equal(typeof node_entry[name], has_imports ? 'function' : 'undefined', name);
		}
	});
});

// What the facade hands back: the raw engine RETURNS a parse failure in its product's place,
// as the plain `{ok: false, error}` the facade passes through unchanged — no `Error` built,
// nothing thrown. Read off the glue module the entry initialized, past the facade.
describe(`raw engine parse failure (tsv_wasm.js): ${pkg_dir}`, () => {
	const ERROR_KEYS = ['kind', 'message', 'frame', 'start', 'end', 'loc'];

	it("a returned {ok: false, error} whose span is a wire node's", async () => {
		const raw = await import(`../${pkg_dir}/tsv_wasm.js`);
		const source = 'let a;\nconst = ;';
		const calls: Array<() => any> = [];
		if (has_parse) {
			calls.push(() => raw.parse_tape_typescript(source));
		}
		if (has_format) calls.push(() => raw.format_typescript(source));
		for (const call of calls) {
			const result = call();
			assert.deepEqual(Object.keys(result), ['ok', 'error']);
			assert.equal(result.ok, false);
			assert.ok(!(result.error instanceof Error), 'a plain object, no Error built');
			assert.deepEqual(Object.keys(result.error), ERROR_KEYS);
			const { message: _message, ...rest } = result.error;
			assert.deepEqual(rest, {
				kind: 'parse',
				frame: '2:7 const = ;\n          ^ here',
				start: 13,
				end: 13,
				loc: { start: { line: 2, column: 6 }, end: { line: 2, column: 6 } }
			});
		}
		// a success is the product itself — the tape's words, the formatted code — and no raw
		// export emits the JSON wire
		if (has_parse) {
			assert.ok(raw.parse_tape_typescript('x;') instanceof Uint32Array);
			// nor does a published build compile the bench-only `parse_internal_*`
			for (const gone of [
				'parse_typescript',
				'parse_typescript_json',
				'parse_internal_typescript'
			]) {
				assert.equal(raw[gone], undefined, gone);
			}
		}
		if (has_format) assert.equal(raw.format_typescript('x'), 'x;\n');
	});

	// a format's refusal of a source that parses: returned too, `kind: 'refused'`, its span
	// the CR
	it(
		'a format refusal: a returned {ok: false, error}, kind refused',
		{
			skip: !has_format
		},
		async () => {
			const raw = await import(`../${pkg_dir}/tsv_wasm.js`);
			const result = raw.format_svelte(LONE_CR_TAG_COMMENT);
			assert.equal(result.ok, false);
			assert.deepEqual(Object.keys(result.error), ERROR_KEYS);
			const { message, frame: _frame, ...rest } = result.error;
			assert.equal(message, LONE_CR_REFUSAL);
			assert.deepEqual(rest, {
				kind: 'refused',
				start: 9,
				end: 10,
				loc: { start: { line: 1, column: 9 }, end: { line: 1, column: 10 } }
			});
		}
	);
});

// Locations helper (locations.js, re-exported from index.js) and `{locations: true}` — the
// tape decoder's loc mode, `loc` built from `start`/`end` + source as the tape decodes, under
// the rules the helper reconstructs by (`locations_core.js`, which both import). These assert
// the shipped package's wiring end to end: the two agree, and the located tree keeps the
// native wire's key order (`loc` after `end`, `name_loc` after `name`). Whether they equal
// the Rust `loc` emitter is `npm run check:tape`'s and `npm run check:loc`'s (every fixture
// document) and `tests/loc_definition.rs`'s, which grade the engine itself, and at corpus
// scale the bench's `+locations` rows run it too.
describe(`locations helper (index.js): ${pkg_dir}`, { skip: !has_parse }, () => {
	it('`{locations: true}` is the reconstruction of the default parse, in wire key order', () => {
		const ts = 'const x = 1;\nconst y = 2;\n';
		const located = ok_ast(parse_entry.parse_typescript(ts, { locations: true }));
		assert.deepEqual(
			located,
			parse_entry.reconstruct_locations(ts, ok_ast(parse_entry.parse_typescript(ts)))
		);
		assert.equal(loc_key_order(located), null);
		assert.deepEqual(Object.keys(located.body[0]).slice(0, 4), ['type', 'start', 'end', 'loc']);
		// acorn's `loc`: 1-based line, 0-based UTF-16 column, on every node
		assert.deepEqual(located.body[1].loc, {
			start: { line: 2, column: 0 },
			end: { line: 2, column: 12 }
		});
		assert.deepEqual(located.body[1].declarations[0].id.loc, {
			start: { line: 2, column: 6 },
			end: { line: 2, column: 7 }
		});
	});

	it('a named subtree reconstructs as it sits in the located parse', () => {
		const sv = '<p>x</p>';
		// named, the subtree reconstructs under Svelte's rule, `name_loc` included
		const fragment = parse_entry.reconstruct_locations(
			sv,
			ok_ast(parse_entry.parse_svelte(sv)).fragment,
			{
				language: 'svelte'
			}
		);
		assert.deepEqual(
			fragment.nodes[0].name_loc,
			ok_ast(parse_entry.parse_svelte(sv, { locations: true })).fragment.nodes[0].name_loc
		);
	});

	it("a locator's lookups agree with the located parse", () => {
		const ts = 'const x = 1;\nconst y = 2;\n';
		const located = ok_ast(parse_entry.parse_typescript(ts, { locations: true }));
		const spans = ok_ast(parse_entry.parse_typescript(ts));
		const locator = parse_entry.create_locator(ts, { language: 'typescript' });
		assert.deepEqual(locator.loc_of(spans.body[0]), located.body[0].loc);
		assert.deepEqual(locator.loc_of(spans.body[1]), located.body[1].loc);
		// one offset at a time, in the same coordinates
		assert.deepEqual(locator.position_at(spans.body[1].start), located.body[1].loc.start);
	});

	it('CSS: `loc` on every node on request, LF-only', () => {
		const css = 'a {\r\n\tcolor: red;\r}\n';
		const located = ok_ast(parse_entry.parse_css(css, { locations: true }));
		assert.deepEqual(
			located,
			parse_entry.reconstruct_locations(css, ok_ast(parse_entry.parse_css(css)))
		);
		assert.equal(loc_key_order(located), null);
		// a lone CR opens no line in a CSS document (it is a column), and the CRLF's LF ends
		// line 1: the rule closes on line 2 after `\tcolor: red;\r}`
		assert.deepEqual(located.children[0].loc, {
			start: { line: 1, column: 0 },
			end: { line: 2, column: 14 }
		});
	});

	// Svelte's reconstruction restores the Svelte-only fields too — `name_loc` on elements,
	// attributes and directives, and `character` on the positions Svelte's own template
	// reader creates — so `{locations: true}` must hand the facade's language through.
	it('Svelte: `{locations: true}` restores name_loc and character', () => {
		const sources = [
			'<script>\nconst x = 1;\n</script>\n\n<div class="a" on:click|preventDefault={x} {x} { x }>\n\t{@const y = x}\n\t{#each [x] as item}{item}{/each}\n</div>\n{#snippet row(a)}{a}{/snippet}',
			'<svelte:options /* o */ runes />\n<div /* c */ class="a">\n\t{#each xs as { a, b: [c] }, i (a)}{a}{/each}\n</div>\n<style>\n/* s */\np { color: red; }\n</style>\n'
		];
		for (const sv of sources) {
			const located = ok_ast(parse_entry.parse_svelte(sv, { locations: true }));
			assert.deepEqual(
				located,
				parse_entry.reconstruct_locations(sv, ok_ast(parse_entry.parse_svelte(sv)), {
					language: 'svelte'
				}),
				JSON.stringify(sv.slice(0, 60))
			);
		}
		const located = ok_ast(parse_entry.parse_svelte(sources[0], { locations: true }));
		assert.equal(loc_key_order(located), null);
		const div = located.fragment.nodes.find((n: any) => n.type === 'RegularElement');
		assert.deepEqual(Object.keys(div).slice(0, 6), [
			'type',
			'start',
			'end',
			'loc',
			'name',
			'name_loc'
		]);
		const name_at = sources[0].indexOf('<div') + 1;
		assert.deepEqual(div.name_loc, {
			start: { line: 5, column: 1, character: name_at },
			end: { line: 5, column: 4, character: name_at + 3 }
		});
		assert.match(JSON.stringify(located), /"character":/);
	});

	it('a leading BOM is elided for Svelte (as its wire is) and counted for TypeScript', () => {
		// Svelte's `parse` strips the BOM before parsing, so the wire's first element
		// starts at 0 and its `name_loc` is column 1; the helper indexes the same
		// BOM-less string, or every line-1 column and name span would read one off.
		const sv = '\ufeff<div class="a">x</div>\n<span>y</span>';
		const sv_located = ok_ast(parse_entry.parse_svelte(sv, { locations: true }));
		assert.equal(sv_located.fragment.nodes[0].start, 0);
		assert.equal(sv_located.fragment.nodes[0].name_loc.start.column, 1);
		assert.equal(sv_located.fragment.nodes[0].loc.start.column, 0);
		// acorn counts the BOM as whitespace: the first statement sits at offset 1, column 1
		const ts_located = ok_ast(
			parse_entry.parse_typescript('\ufeffconst x = 1;', { locations: true })
		);
		assert.equal(ts_located.body[0].start, 1);
		assert.equal(ts_located.body[0].loc.start.column, 1);
	});

	// One line rule per DOCUMENT: a TypeScript document counts ECMAScript's terminators, a
	// Svelte document `\n` alone — in its `<script>`, template expressions and `<style>` too.
	it('a lone CR / U+2028 / U+2029 follows its document rule in both languages', () => {
		const script = 'let a = 1;\rlet b = 2;\u2028let c = 3;\u2029let d = 4;\r\nlet e = 5;';
		const ts_located = ok_ast(parse_entry.parse_typescript(script, { locations: true }));
		assert.equal(ts_located.body[4].loc.start.line, 5, 'TypeScript counts every terminator');
		const sv = `<script>\n${script}\n</script>\n<p>{x\r+\u2028y}</p>\n`;
		const sv_located = ok_ast(parse_entry.parse_svelte(sv, { locations: true }));
		// the script's lone CR / LS / PS open no line; its CRLF is one LF
		assert.equal(sv_located.instance.content.body[3].loc.start.line, 2, 'Svelte counts LF alone');
		assert.equal(sv_located.instance.content.body[4].loc.start.line, 3);
	});

	// The hand-written cases above pin the shapes a reader can follow; this one drives the
	// facade over every fixture source in the repo — `.svelte`, `.ts` and `.css`, inputs and
	// variants alike — at the wiring level: `{locations: true}` must be exactly the shipped
	// reconstruction of the default parse in the document's language, the default parse must
	// be that tree minus `loc` / `name_loc`, and `create_locator(...).loc_of` must agree with
	// the reconstruction node for node, so the two entry points cannot drift apart. Whether
	// the reconstruction equals the Rust `loc` emitter is `npm run check:loc`'s, over the
	// same tree, against the native writer.
	it('wires `{locations: true}` exactly, over every fixture source', () => {
		const roots = [join(repo_root, 'tests/fixtures'), join(repo_root, 'tests/fixtures_compile')];
		const files: Array<[string, 'svelte' | 'typescript' | 'css']> = [];
		const collect = (dir: string): void => {
			for (const entry of readdirSync(dir, { withFileTypes: true })) {
				const p = join(dir, entry.name);
				if (entry.isDirectory()) collect(p);
				else if (entry.name.endsWith('.svelte')) files.push([p, 'svelte']);
				else if (entry.name.endsWith('.ts')) files.push([p, 'typescript']);
				else if (entry.name.endsWith('.css')) files.push([p, 'css']);
			}
		};
		for (const r of roots) if (existsSync(r)) collect(r);
		assert.ok(files.length > 500, `expected the fixture tree, found ${files.length} sources`);

		const parse = (language: string, source: string, options: object): any =>
			language === 'svelte'
				? ok_ast(parse_entry.parse_svelte(source, options))
				: language === 'css'
					? ok_ast(parse_entry.parse_css(source, options))
					: ok_ast(parse_entry.parse_typescript(source, options));
		// every object with numeric `start`/`end`, in walk order
		const spanned = (node: any, out: Array<any> = []): Array<any> => {
			if (Array.isArray(node)) {
				for (const x of node) spanned(x, out);
			} else if (node && typeof node === 'object') {
				if (typeof node.start === 'number' && typeof node.end === 'number') out.push(node);
				for (const k of Object.keys(node)) {
					if (k !== 'loc' && k !== 'name_loc') spanned(node[k], out);
				}
			}
			return out;
		};
		// a regex or BigInt literal's value (acorn's `RegExp` / `bigint`) spelled as its literal,
		// so the two trees' values compare rather than throw in `JSON.stringify`
		const without_locations = (key: string, value: unknown): unknown =>
			key === 'loc' || key === 'name_loc' ? undefined : literal_values_replacer(key, value);

		const findings: Array<string> = [];
		const graded = { svelte: 0, typescript: 0, css: 0 };
		let loc_of_checked = 0;
		for (const [file, language] of files) {
			// `readFileSync(…, 'utf8')` keeps a leading BOM, which each wire reads its own way
			const source = readFileSync(file, 'utf8');
			const goal_marker = join(dirname(file), 'goal');
			const options =
				language === 'typescript' &&
				existsSync(goal_marker) &&
				readFileSync(goal_marker, 'utf8').trim() === 'script'
					? { sourceType: 'script' }
					: {};
			let span_only;
			try {
				span_only = parse(language, source, options);
			} catch (e) {
				// a crash is no rejection: the test fails on it, naming the file
				if (is_tsv_crash(e)) throw new Error(`tsv crashed on ${file}: ${crash_text(e)}`);
				continue; // a source tsv rejects (input_invalid_*, tsv_rejects, a non-module `.ts`)
			}
			// outside the `try`: a source the default parse accepts must take `{locations: true}`
			// too, so a throw there fails the test rather than skipping the file
			const located = parse(language, source, { ...options, locations: true });
			graded[language]++;
			const rel = file.slice(repo_root.length + 1);
			if (
				JSON.stringify(located, without_locations) !==
				JSON.stringify(span_only, literal_values_replacer)
			) {
				findings.push(`${rel}: the default parse is not the located one minus loc/name_loc`);
			}
			// the per-node entry point, asked before `reconstruct` mutates the same tree
			const locator = parse_entry.create_locator(source, { language });
			const nodes = spanned(span_only);
			const answers = nodes.map((n) => locator.loc_of(n));
			const recon = parse_entry.reconstruct_locations(source, span_only, { language });
			if (!isDeepStrictEqual(recon, located)) {
				findings.push(`${rel}: {locations: true} differs from reconstruct_locations`);
			}
			nodes.forEach((n, i) => {
				loc_of_checked++;
				const { start, end } = n.loc;
				const plain = {
					start: { line: start.line, column: start.column },
					end: { line: end.line, column: end.column }
				};
				if (!deep_equal_json(answers[i], plain)) {
					findings.push(`${rel}: loc_of disagrees with reconstruct on ${n.type}@${n.start}`);
				}
			});
		}

		assert.ok(
			graded.svelte > 500,
			`expected to parse most .svelte fixtures, parsed ${graded.svelte}`
		);
		assert.ok(graded.typescript > 0 && graded.css > 0, `graded ${JSON.stringify(graded)}`);
		assert.ok(loc_of_checked > 10_000, `expected a broad comparison, asked ${loc_of_checked}`);
		assert.deepEqual(findings.slice(0, 10), [], `${findings.length} mismatches`);
	});
});

// Browser entry (browser.js) — tests the init guard wrapper.
// Imports browser.js which does NOT auto-init WASM, then tests:
// - Pre-init guard throws a clear error
// - Post-init_sync: format functions work, init is idempotent
describe(`browser entry (browser.js): ${pkg_dir}`, () => {
	let browser: any;
	/** The `./parse` entry's lazy condition (`parse_browser.js`), whose guard reads the root's
	 * ready flag (`lazy.js`); the root itself in the format-only package, which has none. */
	let browser_parse: any;
	/** Both lazy entries' exports as one table. */
	let browser_all: any;

	it('import browser.js and parse_browser.js', async () => {
		browser = await import(`../${pkg_dir}/browser.js`);
		browser_parse = has_parse ? await import(`../${pkg_dir}/parse_browser.js`) : browser;
		browser_all = { ...browser, ...browser_parse };
	});

	// a parse-only consumer initializes through the path it parses from: the lazy `./parse`
	// entry re-exports the root's lifecycle — the same bindings, so one ready flag
	it('the lazy ./parse entry carries the root lifecycle', { skip: !has_parse }, () => {
		for (const name of ['init', 'init_sync', 'reinstantiate']) {
			assert.equal(typeof browser_parse[name], 'function', name);
			assert.strictEqual(browser_parse[name], browser[name], name);
		}
		assert.equal(browser_parse.wasm_module, undefined);
	});

	// the lazy entry builds its own facade over the guarded engine functions, and writes
	// its own `init` / `init_sync` / class wrappers, so its names are graded apart from
	// the node entry's — and its lone-surrogate refusal BEFORE init, which the facade
	// answers ahead of the guard
	register_facade_surface_suite(`browser.js (lazy entry, before init): ${pkg_dir}`, () => browser);
	if (has_parse && has_format) {
		register_facade_surface_suite(
			`parse_browser.js (lazy ./parse entry, before init): ${pkg_dir}`,
			() => browser_parse
		);
	}

	it('exports throw before init', () => {
		const guarded = has_format ? 'format_typescript' : 'parse_typescript';
		assert.throws(() => browser[guarded]('const x = 1'), /WASM not initialized/);
		// the `./parse` entry's guard reads the same flag
		if (has_parse) {
			assert.throws(() => browser_parse.parse_typescript('const x = 1'), /WASM not initialized/);
			assert.throws(() => browser_parse.parse_css('a {}'), /WASM not initialized/);
		}
	});

	// The facade reads the options bag before it calls into the engine, so a bad bag
	// reports itself even before init — the guard is for a well-formed call.
	it('a bad options bag is reported as itself before init', () => {
		const guarded = has_format ? 'format_typescript' : 'parse_typescript';
		assert.throws(() => browser[guarded]('x', { sourceTpye: 'script' }), /unknown \w+ option/);
	});

	// The class exports are the one family that cannot take a per-call guard, so
	// the lazy entry wraps each in a guarded subclass. Without it, `new
	// IgnoreStack()` before init reaches the glue's `wasm.ignorestack_new()` with
	// `wasm` still undefined and reports an opaque `TypeError` — a different
	// answer to the same mistake every function export names plainly.
	it(
		'constructing a class export before init throws the friendly error',
		{ skip: !has_format },
		() => {
			assert.throws(() => new browser.IgnoreStack(), /WASM not initialized/);
		}
	);

	it('reconstruct_locations works BEFORE init (pure JS, no WASM)', { skip: !has_parse }, () => {
		// A hand-built span-only node — no parse needed, so this runs before the
		// init_sync below, proving the helper carries no init guard (it never
		// touches WASM). This is why browser.js re-exports it directly.
		const ast = { type: 'Program', start: 0, end: 5, body: [] };
		const out = browser_parse.reconstruct_locations('x = 1', ast);
		assert.deepEqual(out.loc, {
			start: { line: 1, column: 0 },
			end: { line: 1, column: 5 }
		});
	});

	it('init_sync initializes WASM', () => {
		const wasm = readFileSync(new URL(`../${pkg_dir}/tsv_wasm_bg.wasm`, import.meta.url));
		assert.equal(browser.init_sync({ module: wasm }), undefined);
	});

	// the parse-failure table over the lazy entry, now initialized — the same facade over
	// the same guarded engine functions, reached through the other entry's wiring
	register_parse_failure_suite(
		`browser.js + parse_browser.js (lazy entries): ${pkg_dir}`,
		() => browser_all
	);
	if (variant === 'all') {
		register_strip_api_suite(
			`browser.js + parse_browser.js (lazy entries): ${pkg_dir}`,
			() => browser_all
		);
		register_imports_api_suite(
			`browser.js + parse_browser.js (lazy entries): ${pkg_dir}`,
			() => browser_all
		);
	}

	it('format functions work after init', { skip: !has_format }, () => {
		assert.equal(ok_code(browser.format_typescript('const   x=1')), 'const x = 1;\n');
		assert.equal(ok_code(browser.format_css('a{color:red}')), 'a {\n\tcolor: red;\n}\n');
		assert.equal(ok_code(browser.format_svelte('<div   >x</div   >')), '<div>x</div>\n');
	});

	// one `init_sync` through the root serves the `./parse` entry: the flag is `lazy.js`'s, shared
	it('parse works after init', { skip: !has_parse }, () => {
		assert.equal(ok_ast(browser_parse.parse_typescript('const x = 1;')).type, 'Program');
		assert.deepEqual(
			ok_ast(browser_parse.parse_svelte('<p>{a}</p>')),
			ok_ast(parse_entry.parse_svelte('<p>{a}</p>'))
		);
	});

	// Regression: the guard wrappers once hardcoded a single `(source)` param,
	// silently dropping every later argument in the browser entry only.
	it('the init guard forwards extra args (parse options)', { skip: !has_parse }, () => {
		const program = ok_ast(
			browser_parse.parse_typescript('var await = 1;', {
				sourceType: 'script',
				locations: true
			})
		);
		assert.equal(program.sourceType, 'script');
		assert.ok(program.loc);
	});

	it('the init guard forwards extra args (format options)', { skip: !has_format }, () => {
		assert.equal(
			ok_code(browser.format_typescript('await => 1;', { sourceType: 'script' })),
			'(await) => 1;\n'
		);
	});

	// The other half of the guarded subclass: everything but the constructor
	// guard is still the base class's — the prototype methods, `free()`, and an
	// `instanceof` that answers for the name the entry exports.
	it('a class export constructs and works after init', { skip: !has_format }, () => {
		const stack = new browser.IgnoreStack();
		assert.ok(stack instanceof browser.IgnoreStack);
		stack.push_gitignore('', 'build/\n');
		assert.equal(stack.is_ignored('build/x.ts', false), true);
		assert.equal(stack.is_ignored('src/x.ts', false), false);
		stack.free();
	});

	it('init is idempotent after init_sync', async () => {
		// Should resolve without re-fetching — just returns early
		await browser.init();
		if (has_format) {
			assert.equal(ok_code(browser.format_typescript('const   x=1')), 'const x = 1;\n');
		} else {
			assert.equal(ok_ast(browser_parse.parse_typescript('const x = 1;')).type, 'Program');
		}
	});
});

// Overlapping inits must keep ONE instance. The glue's async init checks `wasm` only
// before its awaits, so an `init()` overlapping another `init()`, or an `init_sync()`
// that ran during the await, once instantiated a second instance that silently replaced
// the first when it finished last — and a handle minted in between then read the other
// instance's memory, answering wrongly with no stale-handle error. Each case runs in a
// worker thread: a fresh isolate is the only way to get an uninitialized copy of the
// lazy entry here, since this file's own `browser` import is initialized above.
describe(`overlapping init (browser.js): ${pkg_dir}`, () => {
	const browser_url = new URL(`../${pkg_dir}/browser.js`, import.meta.url).href;
	/** A worker-side expression: whether this variant's engine answers correctly. */
	const works = has_format
		? `tsv.format_typescript('const   x=1').code === 'const x = 1;\\n'`
		: `tsv.parse_typescript('const x = 1;').ast.type === 'Program'`;
	/** Run `body` in a worker over a fresh import of the lazy entry bound to `tsv`, with
	 * `module` (the compiled module) and `instantiations` (a running count of
	 * `WebAssembly.instantiate` calls) in scope; resolves to what `body` posts. */
	const run_in_worker = (body: string): Promise<unknown> =>
		new Promise((resolve, reject) => {
			const source = `import {workerData, parentPort} from 'node:worker_threads';
				const module = workerData.module;
				let instantiations = 0;
				const instantiate = WebAssembly.instantiate;
				WebAssembly.instantiate = (...args) => {
					instantiations++;
					return instantiate(...args);
				};
				const tsv = await import(${JSON.stringify(browser_url)});
				${body}`;
			const worker = new Worker(source, {
				eval: true,
				workerData: { module: node_entry.wasm_module }
			});
			worker.on('message', (message) => {
				void worker.terminate();
				resolve(message);
			});
			worker.on('error', reject);
		});

	it('two overlapping init() calls instantiate once', async () => {
		const result = await run_in_worker(
			`await Promise.all([
					tsv.init({module_or_path: module}),
					tsv.init({module_or_path: module})
				]);
				parentPort.postMessage({instantiations, works: ${works}});`
		);
		assert.deepEqual(result, { instantiations: 1, works: true });
	});

	// the shared in-flight init is cleared when it fails, so a failed init never wedges
	// the entry: a later init() with good bytes initializes it
	it('a failed init() can be retried', async () => {
		const result = await run_in_worker(
			`const failed = await tsv.init({module_or_path: new Uint8Array([0, 1, 2, 3])}).then(
					() => 'resolved',
					(error) => error.constructor.name
				);
				await tsv.init({module_or_path: module});
				parentPort.postMessage({failed, works: ${works}});`
		);
		assert.deepEqual(result, { failed: 'CompileError', works: true });
	});

	it(
		'an init_sync during a pending init() keeps the instance its handles were minted on',
		{ skip: !has_format },
		async () => {
			const result = await run_in_worker(
				`const pending = tsv.init({module_or_path: module});
					tsv.init_sync({module});
					const stack = new tsv.IgnoreStack();
					stack.push_gitignore('', 'keep_me/\\n');
					const before = stack.is_ignored('keep_me/x.ts', false);
					await pending;
					const other = new tsv.IgnoreStack();
					other.push_gitignore('', 'zzz\\n');
					parentPort.postMessage({
						before,
						after: stack.is_ignored('keep_me/x.ts', false),
						unrelated: stack.is_ignored('zzz', false),
						other: other.is_ignored('zzz', false)
					});`
			);
			assert.deepEqual(result, { before: true, after: true, unrelated: false, other: true });
		}
	);
});

// The worker-pool contract: the node entry exposes its compiled module, and the
// `./worker` entry initializes from one. `cli.js` is the first consumer, but the
// pair is public API — a caller fanning tsv across threads needs both halves,
// and neither is obtainable otherwise (the `.wasm` file is not an exports entry,
// and the bare specifier always resolves to the auto-init entry under Node).
describe(`worker entry (worker.js): ${pkg_dir}`, () => {
	it('the node entry exposes its compiled WebAssembly.Module', () => {
		assert.ok(node_entry.wasm_module instanceof WebAssembly.Module);
	});

	it('a worker initializes from that module and formats', async () => {
		const worker_url = new URL(`../${pkg_dir}/worker.js`, import.meta.url).href;
		const source = has_format
			? `import {workerData, parentPort} from 'node:worker_threads';
				const tsv = await import(${JSON.stringify(worker_url)});
				tsv.init_sync({module: workerData.module});
				parentPort.postMessage(tsv.format_typescript('const   x=1').code);`
			: `import {workerData, parentPort} from 'node:worker_threads';
				const tsv = await import(${JSON.stringify(worker_url)});
				tsv.init_sync({module: workerData.module});
				parentPort.postMessage(tsv.parse_typescript('const x = 1;').ast.type);`;
		const result = await new Promise((resolve, reject) => {
			// `eval: true` resolves bare specifiers against the cwd, which is why
			// the worker entry goes in as an absolute URL rather than a relative one
			const worker = new Worker(source, {
				eval: true,
				workerData: { module: node_entry.wasm_module }
			});
			worker.on('message', (message) => {
				void worker.terminate();
				resolve(message);
			});
			worker.on('error', reject);
		});
		assert.equal(result, has_format ? 'const x = 1;\n' : 'Program');
	});

	// `worker.js` is `export *` from `browser.js`, so the two are ONE module instance, and one
	// `init_sync` through either name serves both; a second copy of the wrappers would carry its
	// own `_ready` flag and leave the other name refusing. A worker isolate is the only place
	// either entry is still uninitialized, since this file's own `browser` import is initialized
	// above.
	it('an init_sync through ./worker serves browser.js: one module instance', async () => {
		const worker_url = new URL(`../${pkg_dir}/worker.js`, import.meta.url).href;
		const browser_url = new URL(`../${pkg_dir}/browser.js`, import.meta.url).href;
		const exercise = has_format
			? `browser.format_typescript('const   x=1').code`
			: `browser.parse_typescript('const x = 1;').ast.type`;
		// each answer caught, so a second instance reports which claim it broke
		const source = `import {workerData, parentPort} from 'node:worker_threads';
			const worker = await import(${JSON.stringify(worker_url)});
			const browser = await import(${JSON.stringify(browser_url)});
			worker.init_sync({module: workerData.module});
			const attempt = (f) => {
				try {
					return f();
				} catch (error) {
					return error.message;
				}
			};
			parentPort.postMessage({
				same_bindings: worker.init_sync === browser.init_sync,
				out: attempt(() => ${exercise}),
				constructs: typeof browser.IgnoreStack === 'function'
					? attempt(() => {
							const stack = new browser.IgnoreStack();
							stack.free();
							return stack instanceof worker.IgnoreStack;
						})
					: null
			});`;
		const result = await new Promise((resolve, reject) => {
			const worker = new Worker(source, {
				eval: true,
				workerData: { module: node_entry.wasm_module }
			});
			worker.on('message', (message) => {
				void worker.terminate();
				resolve(message);
			});
			worker.on('error', reject);
			// a worker that exits without posting fails the case rather than hanging it
			worker.on('exit', (code) => reject(new Error(`worker exited (${code}) before posting`)));
		});
		assert.deepEqual(result, {
			same_bindings: true,
			out: has_format ? 'const x = 1;\n' : 'Program',
			constructs: has_format ? true : null
		});
	});
});

// Resolution through the package's `exports` map — the one claim nothing else
// here makes. Every other entry test imports by relative path, which bypasses
// the map entirely: a `.` map whose conditions were ordered `default` before
// `node` would hand Node the lazy browser entry (no auto-init, no
// `wasm_module`) and every one of those tests would still pass. So this stages
// the built package under a temp `node_modules/@fuzdev/<name>` and drives it
// from a child process whose cwd is that consumer — the real resolution path,
// conditions and all.
//
// The `./worker` half runs in a worker thread that imports the subpath by bare
// specifier, the shape the package documents for a fan-out consumer: `cli.js`
// reaches its own copy relatively, so this is the only place the public subpath
// is exercised as published.
const pkg_name = PKG_NAMES[variant];
const consumer_dir = mkdtempSync(join(tmpdir(), 'tsv-consumer-'));
const consumer_link = join(consumer_dir, 'node_modules', pkg_name);
mkdirSync(dirname(consumer_link), { recursive: true });
// A symlink, not a copy: these packages declare no dependencies and import
// nothing but their own relative files, so Node resolving the link to its
// real path changes no answer. (The napi loader's suite copies instead — its
// `createRequire` resolves `@fuzdev/tsv-<triple>` from the module's REAL
// path, which a link puts outside the staged `node_modules`.) 'junction' so
// this works on Windows without the developer-mode symlink privilege; the
// type argument is ignored on POSIX.
symlinkSync(fileURLToPath(new URL(`../${pkg_dir}`, import.meta.url)), consumer_link, 'junction');
// A second consumer whose copy of the package holds ONLY what the `./locations` subpath
// claims to need — package.json and the helper (with the internal module it imports), no
// engine at all. Importing the subpath
// there and using it is the proof that it loads no engine: there is none to load. A copy,
// not a link, since the point is what is absent.
const locations_only_dir = mkdtempSync(join(tmpdir(), 'tsv-locations-only-'));
if (has_parse) {
	const pkg_copy = join(locations_only_dir, 'node_modules', pkg_name);
	mkdirSync(pkg_copy, { recursive: true });
	for (const file of [
		'package.json',
		'locations.js',
		'locations_core.js',
		'locations.d.ts',
		'tsv_ast.d.ts'
	]) {
		cpSync(fileURLToPath(new URL(`../${pkg_dir}/${file}`, import.meta.url)), join(pkg_copy, file));
	}
}
// Staged and torn down at FILE scope, not inside the suite: a hook registered
// in a `describe` does not run when a `--test-name-pattern` filters that suite
// out, while the body that made the directory runs regardless — so the natural
// way to iterate on one of these tests would leak a staging per run.
after(() => {
	// Unlink the link FIRST. `rmSync` unlinks symlinks rather than following
	// them, but the blast radius if that ever changed is the built package this
	// whole file tests, so the removal never gets the chance. Best-effort on
	// both: a cleanup failure must not fail an otherwise-green suite.
	try {
		unlinkSync(consumer_link);
	} catch {
		// already gone — the rmSync below still clears the directory
	}
	for (const dir of [consumer_dir, locations_only_dir]) {
		try {
			rmSync(dir, { recursive: true, force: true });
		} catch {
			// leaked into the OS temp dir, which is harmless
		}
	}
});

describe(`bare-specifier resolution (exports map): ${pkg_dir}`, () => {
	/** Whichever export this variant has, on an already-initialized module. */
	const exercise = (mod: string) =>
		has_format
			? `${mod}.format_typescript('const   x=1').code`
			: `${mod}.parse_typescript('const x = 1;').ast.type`;
	const expected = has_format ? 'const x = 1;\n' : 'Program';

	const worker_source = `import {workerData, parentPort} from 'node:worker_threads';
const tsv = await import(${JSON.stringify(`${pkg_name}/worker`)});
let guard;
try {
	${exercise('tsv')};
	guard = 'did not throw';
} catch (error) {
	guard = error.message;
}
tsv.init_sync({module: workerData.module});
parentPort.postMessage({guard, has_wasm_module: 'wasm_module' in tsv, out: ${exercise('tsv')}});
`;

	// One child answers every question below: each is a resolution fact, and a
	// spawn per fact would pay a fresh WASM init each time.
	const probe_source = `import {Worker} from 'node:worker_threads';
const report = {};
const main = await import(${JSON.stringify(pkg_name)});
report.has_wasm_module = main.wasm_module instanceof WebAssembly.Module;
report.auto_init = ${exercise('main')};
report.package_json = (
	await import(${JSON.stringify(`${pkg_name}/package.json`)}, {with: {type: 'json'}})
).default.name;
report.unexported = await import(${JSON.stringify(`${pkg_name}/browser.js`)}).then(
	() => 'resolved',
	(error) => error.code
);
report.locations = await import(${JSON.stringify(`${pkg_name}/locations`)}).then(
	(mod) => Object.keys(mod).sort(),
	(error) => error.code
);
report.parse = await import(${JSON.stringify(`${pkg_name}/parse`)}).then(
	(mod) => ({
		names: Object.keys(mod).sort(),
		// the subpath shares the root's instance: no init of its own, and a parse works
		works: mod.parse_typescript('const x = 1;').ast.type,
		// its lifecycle is the root's own bindings, re-exported, not a second copy
		same_lifecycle: ['init', 'init_sync', 'reinstantiate'].every((name) => mod[name] === main[name])
	}),
	(error) => error.code
);
report.internals = {};
for (const file of ['node_init.js', 'lazy.js', 'parse_browser.js', 'tape_engine.js', 'tape_decode.js']) {
	report.internals[file] = await import(${JSON.stringify(`${pkg_name}/`)} + file).then(
		() => 'resolved',
		(error) => error.code
	);
}
report.worker = await new Promise((resolve, reject) => {
	const worker = new Worker(${JSON.stringify(worker_source)}, {
		eval: true,
		workerData: {module: main.wasm_module}
	});
	worker.on('message', (message) => {
		void worker.terminate();
		resolve(message);
	});
	worker.on('error', reject);
});
console.log(JSON.stringify(report));
`;
	const probe = spawnSync(process.execPath, ['--input-type=module', '--eval', probe_source], {
		cwd: consumer_dir,
		encoding: 'utf-8'
	});
	const report = probe.status === 0 ? JSON.parse(probe.stdout) : undefined;

	it('the consumer probe runs', () => {
		assert.equal(probe.status, 0, `probe failed:\n${probe.stdout}\n${probe.stderr}`);
	});

	it('the bare specifier resolves to the auto-init node entry', () => {
		assert.equal(
			report?.has_wasm_module,
			true,
			'the `node` condition did not resolve to index.js (no wasm_module on the bare import)'
		);
		assert.equal(report?.auto_init, expected, 'the bare import did not auto-initialize');
	});

	it('the ./worker subpath resolves to the lazy entry, guarded and wasm_module-free', () => {
		assert.match(String(report?.worker?.guard), /WASM not initialized/);
		assert.equal(report?.worker?.has_wasm_module, false);
		assert.equal(report?.worker?.out, expected);
	});

	it('./package.json resolves', () => {
		assert.equal(report?.package_json, pkg_name);
	});

	// The encapsulation half of the same map: an entry file that is not a
	// subpath must stay unreachable, so `./worker` is the only name a consumer
	// can bind the lazy entry by.
	it('a file the exports map does not name is not importable', () => {
		assert.equal(report?.unexported, 'ERR_PACKAGE_PATH_NOT_EXPORTED');
	});

	// The helper alone, by its subpath: exactly its two functions where it ships, and
	// unreachable from the format-only package, which ships no helper.
	it('the ./locations subpath exposes exactly the helper', () => {
		assert.deepEqual(
			report?.locations,
			has_parse ? ['create_locator', 'reconstruct_locations'] : 'ERR_PACKAGE_PATH_NOT_EXPORTED'
		);
	});

	// The parse family by its subpath: exactly the family, the helper and the root's lifecycle
	// (so a parse-only consumer initializes from the path it parses from — the root's own
	// bindings), initialized by the import (the Node condition), and the same names in every
	// package that parses.
	it('the ./parse subpath exposes exactly the parse family and the lifecycle, initialized', () => {
		assert.deepEqual(
			report?.parse,
			has_parse
				? {
						names: [
							'create_locator',
							'init',
							'init_sync',
							'parse_css',
							'parse_svelte',
							'parse_typescript',
							'reconstruct_locations',
							'reinstantiate'
						],
						works: 'Program',
						same_lifecycle: true
					}
				: 'ERR_PACKAGE_PATH_NOT_EXPORTED'
		);
	});

	// the split's internal modules are files, never subpaths
	it('the init and decoder modules are not importable', () => {
		const code = 'ERR_PACKAGE_PATH_NOT_EXPORTED';
		assert.deepEqual(report?.internals, {
			'node_init.js': code,
			'lazy.js': code,
			'parse_browser.js': code,
			'tape_engine.js': code,
			'tape_decode.js': code
		});
	});

	it('the ./locations subpath works with no engine installed', { skip: !has_parse }, () => {
		const source = `const {create_locator, reconstruct_locations} = await import(${JSON.stringify(`${pkg_name}/locations`)});
const src = 'a\\nbc';
const tree = {type: 'Program', start: 0, end: src.length, body: [{type: 'X', start: 2, end: 4}]};
const locator = create_locator(src, {language: 'typescript'});
console.log(JSON.stringify({
	position: locator.position_at(3),
	node: locator.loc_of(tree.body[0]),
	root: reconstruct_locations(src, tree).loc
}));`;
		const run = spawnSync(process.execPath, ['--input-type=module', '--eval', source], {
			cwd: locations_only_dir,
			encoding: 'utf-8'
		});
		assert.equal(run.status, 0, `probe failed:\n${run.stdout}\n${run.stderr}`);
		assert.deepEqual(JSON.parse(run.stdout), {
			position: { line: 2, column: 1 },
			node: { start: { line: 2, column: 0 }, end: { line: 2, column: 2 } },
			root: { start: { line: 1, column: 0 }, end: { line: 2, column: 2 } }
		});
	});
});

// CLI (`tsv` bin, `all` variant only) — subprocess tests against the contract
// the JS CLI mirrors from the native tsv_cli: flags, exit codes, output streams.
describe(`cli (cli.js): ${pkg_dir}`, { skip: variant !== 'all' }, () => {
	const cli_path = fileURLToPath(new URL(`../${pkg_dir}/cli.js`, import.meta.url));
	const run_cli = (args: Array<string>, stdin?: string, cwd?: string) =>
		spawnSync(process.execPath, [cli_path, ...args], {
			encoding: 'utf-8',
			input: stdin,
			cwd
		});

	/** How many unformatted files the pipe rows seed, and the name padding that
	 * makes their changed-path report overflow a pipe. Both thresholds have to be
	 * crossed at once, and they are separate numbers: >768 files so the pool spawns
	 * (which is what flips fd 1 to non-blocking — `WORKER_FILE_THRESHOLD` on the WASM
	 * engine), and >64 KiB of changed-path text so the pipe actually fills. 1200 files
	 * with ordinary names gave ~54 KB and the bug did NOT reproduce — hence the
	 * deliberately long name, worth ~190 KB. The native rows in `tests/cli_tests/`
	 * are shaped by the same pair. */
	const PIPE_TREE_FILES = 1200;
	const PIPE_TREE_PAD = 'p'.repeat(150);
	/** A fresh pipe-overflow tree — fresh per row, since a formatted tree has nothing
	 * left to report; `f(tree)` runs inside the cleanup guard. */
	const with_pipe_tree = (prefix: string, f: (tree: string) => void) => {
		const tree = mkdtempSync(join(tmpdir(), prefix));
		try {
			for (let i = 0; i < PIPE_TREE_FILES; i++) {
				writeFileSync(join(tree, `${PIPE_TREE_PAD}_${i}.ts`), 'const   x=1\n');
			}
			f(tree);
		} finally {
			rmSync(tree, { recursive: true, force: true });
		}
	};
	/** `tsv <args> <pipeline>` through `sh`, with `tree` as the cwd — a pipe needs a
	 * shell, since the condition under test is a second process that drains late or
	 * leaves early. */
	const run_piped = (tree: string, args: string, pipeline: string) =>
		spawnSync(
			'sh',
			['-c', `${JSON.stringify(process.execPath)} ${JSON.stringify(cli_path)} ${args} ${pipeline}`],
			{ encoding: 'utf-8', cwd: tree, maxBuffer: 64 * 1024 * 1024 }
		);

	// Output to a NON-BLOCKING pipe. Sync writes are required here (an async
	// `process.stdout.write` before `process.exit` truncates), but a bare
	// `writeFileSync(1, …)` only survives while fd 1 stays BLOCKING — and this
	// CLI takes that away from itself: spawning the worker pool pipes the
	// workers' stdio through the parent, which initializes `process.stdout` and
	// flips fd 1 to non-blocking. A full pipe then threw `EAGAIN`, killing the
	// run with a Node stack trace and a half-written path AFTER files had
	// already been rewritten — the report lost while the changes were not.
	//
	// Reproducing it needs all three conditions at once, which is why every
	// other test here misses it: enough files to spawn workers, enough output
	// to fill a pipe, and a consumer that does not drain instantly. The `sh -c`
	// wrapper supplies the third; `--jobs` is left at its default so the pool
	// actually spawns.
	it('a slow pipe consumer gets every line, with no crash', { skip: !posix }, () => {
		with_pipe_tree('tsv-pipe-', (tree) => {
			const result = run_piped(tree, 'format .', '| { sleep 1; cat; }');
			assert.equal(result.status, 0, `the run died: ${result.stderr}`);
			assert.doesNotMatch(
				result.stderr,
				/EAGAIN|ReferenceError|^\s*at /m,
				`the CLI crashed writing to a slow pipe: ${result.stderr}`
			);
			assert.equal(
				result.stdout.trim().split('\n').length,
				PIPE_TREE_FILES,
				'the changed-path list was truncated'
			);
			assert.match(result.stderr, new RegExp(`${PIPE_TREE_FILES} formatted`));
		});
	});

	// The other end of the same rule: a consumer that goes away mid-stream is
	// `| head`, and the conventional answer to EPIPE is to stop writing, not to
	// throw. The native CLI answers the same way (`tsv_cli`'s `cli/out.rs`), with
	// its own rows in `tests/cli_tests/` — see docs/cli.md §Multi-File Formatting.
	it('a consumer that exits early is not a crash', { skip: !posix }, () => {
		with_pipe_tree('tsv-pipe-head-', (tree) => {
			const result = run_piped(tree, 'format .', '| head -2');
			assert.doesNotMatch(
				result.stderr,
				/EPIPE|EAGAIN|ReferenceError|^\s*at /m,
				`the CLI crashed on a closed pipe: ${result.stderr}`
			);
		});
	});

	// `--list` builds the listing and writes it once, not a line at a time, as the
	// native CLI does — which is also what decides the cost of a closed reader here:
	// `write_fd` absorbs `EPIPE` by CATCHING it, so a per-path loop would pay a throw
	// and a catch for every remaining path. This row grades the write shape's
	// observable half: the listing still arrives, and a
	// reader that leaves mid-stream is not a crash. Note what it does NOT reach:
	// `--list` returns before any worker is spawned, so fd 1 stays blocking and the
	// `EAGAIN` retry never fires here — this row exercises the plain-`EPIPE` branch
	// alone, and the pool's non-blocking half is the slow-consumer row's.
	it(
		'--list survives a consumer that exits early, and is otherwise complete',
		{ skip: !posix },
		() => {
			with_pipe_tree('tsv-pipe-list-', (tree) => {
				const piped = run_piped(tree, 'format --list .', '| head -2');
				assert.doesNotMatch(
					piped.stderr,
					/EPIPE|ReferenceError|^\s*at /m,
					`--list crashed on a closed pipe: ${piped.stderr}`
				);
				// and unpiped, every path is still there
				const whole = run_cli(['format', '--list', '.'], undefined, tree);
				assert.equal(whole.status, 0, whole.stderr);
				assert.equal(whole.stdout.trim().split('\n').length, PIPE_TREE_FILES);
			});
		}
	);

	// The flag combos both bins refuse rather than accept silently: `--jobs` sizes a
	// pool `--list` never spawns, and `--version` beside a subcommand would drop it.
	it('--list with --jobs is refused like --content with --jobs', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-list-jobs-'));
		try {
			writeFileSync(join(dir, 'a.ts'), 'const   x=1\n');
			const result = run_cli(['format', '--list', '--jobs', '2', '.'], undefined, dir);
			assert.equal(result.status, 2);
			assert.equal(result.stdout, '');
			assert.match(
				result.stderr,
				/^Error: --jobs applies to formatting; --list reports the in-scope set without formatting$/m
			);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	it('--version with a subcommand is refused', () => {
		const result = run_cli(['--version', 'format', '--check', '/nonexistent']);
		assert.equal(result.status, 2);
		assert.equal(result.stdout, '');
		assert.match(result.stderr, /^Error: --version cannot be combined with a subcommand$/m);
		assert.match(result.stderr, /Run tsv --help for more information\./);
		const alone = run_cli(['--version']);
		assert.equal(alone.status, 0);
		assert.match(alone.stdout, /^tsv \d/);
	});

	// A traversal error names its directory absolutely, as every ignore-file warning
	// does, so two spellings of one root report an unreadable subdirectory once.
	it('a traversal error is reported once across spellings of one root', { skip: !posix }, () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-traversal-dedup-'));
		try {
			mkdirSync(join(dir, 't', 'locked'), { recursive: true });
			writeFileSync(join(dir, 't', 'a.ts'), 'const x = 1;\n');
			chmodSync(join(dir, 't', 'locked'), 0o000);
			let readable = true;
			try {
				readdirSync(join(dir, 't', 'locked'));
			} catch {
				readable = false;
			}
			if (readable) return; // root reads anything: nothing to grade
			const result = run_cli(['format', '--list', 't', './t'], undefined, dir);
			assert.equal(result.status, 2, result.stderr);
			const reports = result.stderr.split('\n').filter((l) => l.includes('read_dir failed'));
			assert.equal(reports.length, 1, result.stderr);
			assert.ok(reports[0]!.includes(join(realpathSync(dir), 't', 'locked')), result.stderr);
			assert.deepEqual(result.stdout.trim().split('\n'), ['./t/a.ts']);
		} finally {
			chmodSync(join(dir, 't', 'locked'), 0o755);
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// A `--source-type` the parser has no goal for is refused before stdin is read, so
	// the refusal cannot hang on a writer that has not finished (an open, empty stdin).
	it('a --stdin refusal does not wait for input', async () => {
		for (const [args, code] of [
			[['format', '--stdin', '--parser', 'css', '--source-type', 'module'], 2],
			[['parse', '--stdin', '--parser', 'svelte', '--source-type', 'script'], 2],
			[['format', '--stdin', '--parser', 'css', '--dialect', 'js'], 2]
		] as Array<[Array<string>, number]>) {
			const child = spawn(process.execPath, [cli_path, ...args], {
				stdio: ['pipe', 'pipe', 'pipe']
			});
			let stderr = '';
			child.stderr.setEncoding('utf-8').on('data', (chunk: string) => {
				stderr += chunk;
			});
			// stdin stays open and empty
			const status = await new Promise<number | null>((resolve, reject) => {
				const timer = setTimeout(() => {
					// a child that read first is waiting on us: end it, or the runner waits on it
					child.kill();
					reject(new Error(`${args.join(' ')} waited on stdin instead of refusing`));
				}, 5000);
				child.on('close', (s) => {
					clearTimeout(timer);
					resolve(s);
				});
				child.on('error', reject);
			});
			assert.equal(status, code, stderr);
			assert.ok(stderr.includes(`${args[4]} is only supported for typescript`), stderr);
		}
	});

	// A write error that is neither a closed nor a slow reader — a full disk — aborts
	// loudly with the shipped native binary's abort status, never a verdict code (an
	// uncaught throw exited 1, which reads as `--check`'s would-change).
	it('a write error aborts loudly, not with a verdict code', { skip: !posix }, () => {
		if (!existsSync('/dev/full')) return;
		const dir = mkdtempSync(join(tmpdir(), 'tsv-write-error-'));
		try {
			writeFileSync(join(dir, 'a.ts'), 'const   x=1\n');
			const result = spawnSync(process.execPath, [cli_path, 'format', '--list', '.'], {
				encoding: 'utf-8',
				cwd: dir,
				stdio: ['ignore', openSync('/dev/full', 'w'), 'pipe']
			});
			assert.equal(result.status, 134, result.stderr);
			assert.match(result.stderr, /^failed printing to stdout: ENOSPC/m);
			assert.doesNotMatch(result.stderr, /^\s*at /m, `a stack trace leaked: ${result.stderr}`);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// The READ side of the pipe rule. Whether fd 0 blocks belongs to the open file
	// description the CLI shares with its parent, and a Node parent that opens its own
	// piped `process.stdin` while the CLI runs flips it: libuv opens the pipe handle
	// non-blocking. A `readFileSync(0)` then throws `EAGAIN` the moment the writer
	// pauses, reporting a slow writer as a read error; `read_fd_to_end` waits it out.
	// The shim below IS that parent: it spawns the CLI with an inherited stdin and then
	// touches `process.stdin`, in that order — libuv resets fds 0–2 to blocking in the
	// child ahead of its exec, and `spawn` returns only once the exec has happened, so a
	// flip made before the spawn is undone and one made after lands on the running
	// child. The control run proves the flip: the same shim over a child that reads
	// with `readFileSync(0)` dies of `EAGAIN`, so the row cannot pass vacuously on a
	// Node that stopped flipping. The native twin (`tests/cli_tests/`'s
	// `test_format_stdin_non_blocking_is_waited_out_not_a_read_error`) hands the
	// binary a non-blocking socket end directly.
	const STDIN_FLIP_SHIM = `
		const { spawn } = require('node:child_process');
		const child = spawn(process.argv[1], process.argv.slice(2), { stdio: 'inherit' });
		process.stdin;
		child.on('exit', (code) => process.exit(code ?? 1));
	`;
	/** `node -e STDIN_FLIP_SHIM -- <command...>`, its stdin written in two halves around
	 * a pause long enough for the child to find the pipe empty. */
	const run_under_stdin_flip = (command: Array<string>) =>
		new Promise<{ status: number | null; stdout: string; stderr: string }>((resolve, reject) => {
			const child = spawn(process.execPath, ['-e', STDIN_FLIP_SHIM, '--', ...command], {
				stdio: ['pipe', 'pipe', 'pipe']
			});
			let stdout = '';
			let stderr = '';
			child.stdout.setEncoding('utf-8').on('data', (chunk: string) => {
				stdout += chunk;
			});
			child.stderr.setEncoding('utf-8').on('data', (chunk: string) => {
				stderr += chunk;
			});
			child.on('error', reject);
			child.on('close', (status) => resolve({ status, stdout, stderr }));
			child.stdin.write('const   x   =');
			setTimeout(() => child.stdin.end('   1;\n'), 200);
		});
	it('a non-blocking stdin is waited out, not a read error', { skip: !posix }, async () => {
		const control = await run_under_stdin_flip([
			process.execPath,
			'-e',
			"process.stdout.write(require('node:fs').readFileSync(0, 'utf8'))"
		]);
		assert.match(
			control.stderr,
			/EAGAIN/,
			`the shim did not flip fd 0 to non-blocking: ${control.stderr}`
		);
		const result = await run_under_stdin_flip([
			process.execPath,
			cli_path,
			'format',
			'--stdin',
			'--parser',
			'typescript'
		]);
		assert.equal(result.status, 0, `stderr: ${result.stderr}`);
		assert.equal(result.stdout, 'const x = 1;\n');
	});

	// Two hard links to one inode are two names in scope: nothing reads inodes, so a
	// `--check` lists both, and a format rewrites the inode through the first name and
	// finds the other already formatted. The native pin is `tests/cli_tests/`'s
	// `test_format_hard_links_are_two_names_in_scope`.
	it('hard links to one inode are two names in scope', { skip: !posix }, () => {
		const tree = mkdtempSync(join(tmpdir(), 'tsv-hardlink-'));
		try {
			writeFileSync(join(tree, 'a.ts'), 'const   x=1\n');
			linkSync(join(tree, 'a.ts'), join(tree, 'b.ts'));
			const check = run_cli(['format', '--check', '.'], undefined, tree);
			assert.equal(check.status, 1, check.stderr);
			assert.deepEqual(check.stdout.trim().split('\n'), ['./a.ts', './b.ts']);
			const result = run_cli(['format', '--jobs', '1', '.'], undefined, tree);
			assert.equal(result.status, 0, result.stderr);
			assert.equal(
				result.stdout.trim().split('\n').length,
				1,
				`one rewrite reaches both names: ${result.stdout}`
			);
			assert.equal(readFileSync(join(tree, 'b.ts'), 'utf-8'), 'const x = 1;\n');
			const again = run_cli(['format', '.'], undefined, tree);
			assert.equal(again.status, 0, again.stderr);
			assert.equal(again.stdout, '');
		} finally {
			rmSync(tree, { recursive: true, force: true });
		}
	});

	// The sorted-path order both listings promise is code-point order, the native sort
	// key's byte order — on every name, including one the two runtimes encode
	// differently: an astral-plane character sits above every BMP one by code point but
	// below U+E000..U+FFFF by UTF-16 unit, which is what a plain `sort()` reads. The
	// native pin is `tests/cli_tests/`'s `test_format_lists_in_code_point_order`.
	it('sorted-path order is code-point order', () => {
		const tree = mkdtempSync(join(tmpdir(), 'tsv-code-point-order-'));
		try {
			mkdirSync(join(tree, '.git'));
			writeFileSync(join(tree, '.gitignore'), '*.ts\n');
			// U+FF10 (fullwidth zero) and U+1F600 (a grinning face): UTF-8 bytes EF BC 90 vs
			// F0 9F 98 80, UTF-16 units FF10 vs D83D DE00
			for (const name of ['\uff10.ts', '\u{1f600}.ts']) {
				writeFileSync(join(tree, name), 'const   x=1\n');
			}
			for (const name of ['\uff10.css', '\u{1f600}.css']) {
				writeFileSync(join(tree, name), 'a{}\n');
			}
			const list = run_cli(['format', '--list', '.'], undefined, tree);
			assert.equal(list.status, 0, list.stderr);
			assert.equal(list.stdout, './\uff10.css\n./\u{1f600}.css\n');
			// the diagnostics channel sorts the same way
			const named = run_cli(['format', '--list', '\u{1f600}.ts', '\uff10.ts'], undefined, tree);
			assert.equal(named.status, 0, named.stderr);
			assert.deepEqual(
				named.stderr.split('\n').map((line) => line.split(' is excluded')[0]),
				['warning: \uff10.ts', 'warning: \u{1f600}.ts', '']
			);
		} finally {
			rmSync(tree, { recursive: true, force: true });
		}
	});

	// A path holding a control character or a double quote is printed C-quoted, as
	// `git ls-files` prints one, everywhere a path is printed — the native pin is
	// `tests/cli_tests/`'s `test_format_quotes_a_path_holding_a_control_character_wherever_it_prints_it`;
	// every other path prints as it is, and a warning's re-include patterns stay literal.
	it('a path holding a control character is quoted wherever it prints', { skip: !posix }, () => {
		const tree = mkdtempSync(join(tmpdir(), 'tsv-quoted-'));
		try {
			mkdirSync(join(tree, '.git'));
			mkdirSync(join(tree, 'build'));
			writeFileSync(join(tree, '.gitignore'), 'build/\n');
			for (const name of [
				'a\nb.ts',
				'c\rd.ts',
				'e"f.ts',
				'i\\j.ts',
				'k l.ts',
				'mé.ts',
				'build/n\to.ts'
			]) {
				writeFileSync(join(tree, name), 'const   x=1\n');
			}
			writeFileSync(join(tree, 'g\x1bh.ts'), 'const x = \n');
			const list = run_cli(['format', '--list', '.'], undefined, tree);
			assert.equal(list.status, 0, list.stderr);
			assert.deepEqual(list.stdout.split('\n'), [
				'"./a\\nb.ts"',
				'"./c\\rd.ts"',
				'"./e\\"f.ts"',
				'"./g\\033h.ts"',
				'./i\\j.ts',
				'./k l.ts',
				'./mé.ts',
				''
			]);
			const check = run_cli(['format', '--check', '.'], undefined, tree);
			assert.equal(check.status, 2, check.stderr);
			assert.deepEqual(check.stdout.split('\n'), [
				'"./a\\nb.ts"',
				'"./c\\rd.ts"',
				'"./e\\"f.ts"',
				'./i\\j.ts',
				'./k l.ts',
				'./mé.ts',
				''
			]);
			assert.match(check.stderr, /^error: "\.\/g\\033h\.ts": /m);
			assert.match(check.stderr, /6 would change, 0 unchanged, 1 errors/);
			const named = run_cli(['format', '--list', 'build/n\to.ts'], undefined, tree);
			assert.equal(named.status, 0, named.stderr);
			assert.equal(
				named.stderr,
				'warning: "build/n\\to.ts" is inside build, which a rule in the repo-root .gitignore excludes, so it is not formatted; re-include it by adding `!/build/`, `/build/*` and `!/build/n\to.ts`, in that order, to the repo-root .formatignore\n'
			);
			// a bad argument and a `parse` read failure quote the path the same way
			const missing = run_cli(['format', join(tree, 'no\nfile.ts')]);
			assert.equal(missing.status, 2);
			assert.equal(missing.stderr, `error: "${tree}/no\\nfile.ts": not a file or directory\n`);
			const parse = run_cli(['parse', join(tree, 'no\nfile.ts')]);
			assert.equal(parse.status, 2);
			assert.ok(
				parse.stderr.startsWith(`Error: Error reading file "${tree}/no\\nfile.ts": `),
				parse.stderr
			);
		} finally {
			rmSync(tree, { recursive: true, force: true });
		}
	});

	// `parse` reads one file: a directory is refused by name, ahead of the extension
	// check and of a `--parser` override. The native pin is `test_parse_refuses_a_directory_by_name`.
	it('parse refuses a directory by name', () => {
		const tree = mkdtempSync(join(tmpdir(), 'tsv-parse-dir-'));
		try {
			const dir = join(tree, 'src.ts');
			mkdirSync(dir);
			const expected = `Error: ${dir}: is a directory (one file is expected)\n`;
			for (const args of [
				['parse', dir],
				['parse', '--parser', 'typescript', dir],
				['parse', '--pretty', dir]
			]) {
				const result = run_cli(args);
				assert.equal(result.status, 2, args.join(' '));
				assert.equal(result.stderr, expected, args.join(' '));
				assert.equal(result.stdout, '', args.join(' '));
			}
		} finally {
			rmSync(tree, { recursive: true, force: true });
		}
	});

	it('format --content prints formatted source', () => {
		const result = run_cli(['format', '--content', 'const   x=1', '--parser', 'typescript']);
		assert.equal(result.status, 0);
		assert.equal(result.stdout, 'const x = 1;\n');
	});

	it('--parser accepts the ts alias', () => {
		const result = run_cli(['format', '--content', 'const   x=1', '--parser', 'ts']);
		assert.equal(result.status, 0);
		assert.equal(result.stdout, 'const x = 1;\n');
	});

	it('format --stdin reads stdin', () => {
		const result = run_cli(['format', '--stdin', '--parser', 'css'], 'a{color:red}');
		assert.equal(result.status, 0);
		assert.equal(result.stdout, 'a {\n\tcolor: red;\n}\n');
	});

	it('format --content without --parser exits 2', () => {
		const result = run_cli(['format', '--content', 'const x = 1;']);
		assert.equal(result.status, 2);
		assert.match(result.stderr, /requires --parser/);
	});

	it('format --check --content exits 1 on would-change', () => {
		const result = run_cli(['format', '--check', '--content', 'const   x=1', '--parser', 'ts']);
		assert.equal(result.status, 1);
		assert.match(result.stderr, /would change/);
	});

	it('format --check --content exits 0 on clean input', () => {
		const result = run_cli(['format', '--check', '--content', 'const x = 1;\n', '--parser', 'ts']);
		assert.equal(result.status, 0);
	});

	it('format on invalid syntax exits 2', () => {
		const result = run_cli(['format', '--content', 'const =', '--parser', 'ts']);
		assert.equal(result.status, 2);
		assert.match(result.stderr, /Parse error/);
	});

	it('a format refusal of a source that parses exits 2 as an Error, not a parse error', () => {
		const result = run_cli(['format', '--content', LONE_CR_TAG_COMMENT, '--parser', 'svelte']);
		assert.equal(result.status, 2);
		assert.equal(result.stdout, '');
		assert.ok(result.stderr.startsWith(`Error: ${LONE_CR_REFUSAL}\n`), result.stderr);
	});

	it('unknown flags exit 2 (a usage error)', () => {
		const result = run_cli(['format', '--bogus']);
		assert.equal(result.status, 2);
	});

	it('a bad --parser value exits 2 in both commands (argument-parsing error)', () => {
		for (const command of ['format', 'parse']) {
			const result = run_cli([command, '--content', 'const x = 1;', '--parser', 'bogus']);
			assert.equal(result.status, 2);
			assert.match(result.stderr, /Unknown parser type/);
		}
	});

	it('parse --source-type script accepts `await` as an identifier; module/default reject it', () => {
		const script = run_cli([
			'parse',
			'--content',
			'var await = 1;',
			'--parser',
			'ts',
			'--source-type',
			'script'
		]);
		assert.equal(script.status, 0, script.stderr);
		assert.match(script.stdout, /"sourceType":"script"/);

		// the same source is reserved at Module goal (explicit and default)
		const mod = run_cli([
			'parse',
			'--content',
			'var await = 1;',
			'--parser',
			'ts',
			'--source-type',
			'module'
		]);
		assert.equal(mod.status, 1);
		const dflt = run_cli(['parse', '--content', 'var await = 1;', '--parser', 'ts']);
		assert.equal(dflt.status, 1);
	});

	it('parse emits the span-only wire; --locations adds loc and composes with --source-type', () => {
		const bare = run_cli(['parse', '--content', 'const x = 1;', '--parser', 'ts']);
		assert.equal(bare.status, 0, bare.stderr);
		assert.doesNotMatch(bare.stdout, /"loc"/);
		// the default output is the decoded tree, stringified (byte for byte the native CLI's
		// wire: `scripts/test_napi_npm.ts` holds the two bins to it)
		assert.equal(
			bare.stdout,
			`${JSON.stringify(ok_ast(parse_entry.parse_typescript('const x = 1;')))}\n`
		);
		// --locations is the facade's `{locations: true}`, stringified — in the native CLI's key
		// order, so byte for byte its `--locations` wire (`scripts/test_napi_npm.ts` holds the
		// two bins to it)
		const composed = run_cli([
			'parse',
			'--locations',
			'--source-type',
			'script',
			'--content',
			'var await = 1;',
			'--parser',
			'ts'
		]);
		assert.equal(composed.status, 0, composed.stderr);
		assert.equal(
			composed.stdout,
			`${JSON.stringify(
				ok_ast(
					parse_entry.parse_typescript('var await = 1;', { sourceType: 'script', locations: true })
				)
			)}\n`
		);
		assert.equal(loc_key_order(JSON.parse(composed.stdout)), null);
		assert.match(composed.stdout, /"sourceType":"script"/);
		// svelte carries name_loc on request; css loc
		for (const [parser, source, parse] of [
			['svelte', '<div class="a">x</div>', parse_entry.parse_svelte],
			['css', 'a{color:red}', parse_entry.parse_css]
		] as const) {
			const span = run_cli(['parse', '--content', source, '--parser', parser]);
			assert.equal(span.status, 0, span.stderr);
			assert.doesNotMatch(span.stdout, /"name_loc"|"loc"/);
			const located = run_cli(['parse', '--locations', '--content', source, '--parser', parser]);
			assert.equal(located.status, 0, located.stderr);
			assert.equal(
				located.stdout,
				`${JSON.stringify(ok_ast(parse(source, { locations: true })))}\n`
			);
			assert.equal(loc_key_order(JSON.parse(located.stdout)), null);
		}
		// a regex and a BigInt literal print as the native wire spells them (`{}` and digits),
		// not as the tree's `RegExp` and `bigint`, which `JSON.stringify` cannot write
		const literals = run_cli(['parse', '--content', 'r = /a/g; b = 1_0n;', '--parser', 'ts']);
		assert.equal(literals.status, 0, literals.stderr);
		assert.match(
			literals.stdout,
			/"value":\{\},"raw":"\/a\/g","regex":\{"pattern":"a","flags":"g"\}/
		);
		assert.match(literals.stdout, /"value":"10","raw":"1_0n","bigint":"10"/);
		const pretty_literals = run_cli([
			'parse',
			'--pretty',
			'--locations',
			'--content',
			'b = 1_0n;',
			'--parser',
			'ts'
		]);
		assert.equal(pretty_literals.status, 0, pretty_literals.stderr);
		assert.match(pretty_literals.stdout, /"value": "10",/);
		// --pretty --locations: the same tree, tab-indented
		const pretty = run_cli([
			'parse',
			'--pretty',
			'--locations',
			'--content',
			'const x = 1;',
			'--parser',
			'ts'
		]);
		assert.equal(pretty.status, 0, pretty.stderr);
		assert.match(pretty.stdout, /\n\t"type": "Program"/);
		assert.deepEqual(
			JSON.parse(pretty.stdout),
			ok_ast(parse_entry.parse_typescript('const x = 1;', { locations: true }))
		);
	});

	it('format --source-type script formats an `await` arrow param', () => {
		const result = run_cli([
			'format',
			'--content',
			'await => 1;',
			'--parser',
			'ts',
			'--source-type',
			'script'
		]);
		assert.equal(result.status, 0, result.stderr);
		assert.equal(result.stdout, '(await) => 1;\n');
	});

	it('an invalid --source-type value exits 2 in both commands (arg-error parity)', () => {
		const p = run_cli(['parse', '--content', 'x;', '--parser', 'ts', '--source-type', 'bogus']);
		assert.equal(p.status, 2);
		assert.match(p.stderr, /invalid --source-type/);
		const f = run_cli(['format', '--content', 'x;', '--parser', 'ts', '--source-type', 'bogus']);
		assert.equal(f.status, 2);
		assert.match(f.stderr, /invalid --source-type/);
	});

	it('--source-type on a goalless language is refused (exit 2 in both commands)', () => {
		// the native CLI's `check_source_type_language`, mirrored word for word — svelte
		// hard-wires Module and css has no goal, so naming one must be told, not dropped
		const p = run_cli([
			'parse',
			'--content',
			'<div />',
			'--parser',
			'svelte',
			'--source-type',
			'script'
		]);
		assert.equal(p.status, 2);
		assert.match(p.stderr, /--source-type is only supported for typescript/);
		const f = run_cli([
			'format',
			'--content',
			'a {}',
			'--parser',
			'css',
			'--source-type',
			'module'
		]);
		assert.equal(f.status, 2);
		assert.match(f.stderr, /--source-type is only supported for typescript/);
	});

	it('a path is read in the dialect its extension names, by format and parse', () => {
		// `Dialect::from_extension`, restated in cli.js: the native CLI's table
		// (`tests/cli_tests/format_paths.rs`)
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			const source = 'f(a < (x | y), c > (d));\n';
			const typed = 'f(a<x | y, c>(d));\n';
			for (const [name, is_js] of [
				['a.js', true],
				['a.mjs', true],
				['a.cjs', true],
				['a.svelte.js', true],
				['a.JS', true],
				['a.ts', false],
				['a.mts', false],
				['a.cts', false],
				['a.svelte.ts', false],
				['a.TS', false]
			] as const) {
				const file = join(dir, name);
				writeFileSync(file, source);
				for (const args of [[], ['--parser', 'typescript'], ['--source-type', 'script']]) {
					const parsed = run_cli(['parse', file, ...args]);
					assert.equal(parsed.status, 0, `${name} parses`);
					assert.equal(
						JSON.parse(parsed.stdout).body[0].expression.arguments.length,
						is_js ? 2 : 1,
						`${name} ${args.join(' ')}`
					);
				}
				// `--dialect` wins over the extension
				for (const [dialect, count] of [
					['js', 2],
					['ts', 1]
				] as const) {
					const parsed = run_cli(['parse', file, '--dialect', dialect]);
					assert.equal(parsed.status, 0, parsed.stderr);
					assert.equal(
						JSON.parse(parsed.stdout).body[0].expression.arguments.length,
						count,
						`${name} --dialect ${dialect}`
					);
				}
				const formatted = run_cli(['format', file]);
				assert.equal(formatted.status, 0, `${name} formats`);
				assert.equal(readFileSync(file, 'utf-8'), is_js ? 'f(a < (x | y), c > d);\n' : typed, name);
				rmSync(file);
			}
			// annotations stay accepted in a JS file, and its script retry reads JS
			for (const [source, expected] of [
				['let   a: number = 1;\n', 'let a: number = 1;\n'],
				['with (o) {\n\tf(a < b, c > (d));\n}\n', 'with (o) {\n\tf(a < b, c > d);\n}\n']
			] as const) {
				writeFileSync(join(dir, 'b.js'), source);
				assert.equal(run_cli(['format', join(dir, 'b.js')]).status, 0);
				assert.equal(readFileSync(join(dir, 'b.js'), 'utf-8'), expected);
			}
			// no path names a language, so the text is TypeScript's unless `--dialect` says JS
			const inline = ['format', '--content', source, '--parser', 'typescript'];
			assert.equal(run_cli(inline).stdout, typed);
			assert.equal(run_cli([...inline, '--dialect', 'ts']).stdout, typed);
			assert.equal(run_cli([...inline, '--dialect', 'js']).stdout, 'f(a < (x | y), c > d);\n');
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	it('a module-only extension takes no script retry in path mode', () => {
		// `tsv_ts::Goal::from_extension`, restated in cli.js — `.mjs`/`.mts` are ES
		// modules by name, so the module-then-script fallback has nothing to reach
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			const sloppy = 'with (a) {\n\tb;\n}\n';
			for (const name of ['a.mjs', 'a.mts']) {
				writeFileSync(join(dir, name), sloppy);
				const result = run_cli(['format', join(dir, name)]);
				assert.equal(result.status, 2, `${name} is a module by extension`);
				assert.match(result.stderr, /'with' statement is not allowed in strict mode/);
				assert.equal(readFileSync(join(dir, name), 'utf-8'), sloppy, `${name} untouched`);
			}
			for (const name of ['a.js', 'a.ts', 'a.cjs', 'a.cts']) {
				writeFileSync(join(dir, name), sloppy);
				const result = run_cli(['format', join(dir, name)]);
				assert.equal(result.status, 0, `${name} settles no goal, so the retry reaches it`);
			}
			// the narrowing touches only what the module grammar rejects
			writeFileSync(join(dir, 'ok.mjs'), "import x from 'y';\nconst   z=1\n");
			const valid = run_cli(['format', join(dir, 'ok.mjs')]);
			assert.equal(valid.status, 0);
			assert.equal(
				readFileSync(join(dir, 'ok.mjs'), 'utf-8'),
				"import x from 'y';\nconst z = 1;\n"
			);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	it('format --source-type with a path argument is a usage error (exit 2)', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			writeFileSync(join(dir, 'a.ts'), 'const x = 1;\n');
			const result = run_cli(['format', '--source-type', 'script', join(dir, 'a.ts')]);
			assert.equal(result.status, 2);
			assert.match(result.stderr, /--source-type applies to --content\/--stdin/);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	it('format paths writes in place, recurses, and skips excluded dirs', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			writeFileSync(join(dir, 'a.ts'), 'const   x=1');
			writeFileSync(join(dir, 'clean.css'), 'a {\n\tcolor: red;\n}\n');
			mkdirSync(join(dir, 'nested'));
			writeFileSync(join(dir, 'nested', 'b.svelte'), '<div   >x</div   >');
			mkdirSync(join(dir, 'node_modules'));
			writeFileSync(join(dir, 'node_modules', 'skip.ts'), 'const   y=2');

			const result = run_cli(['format', dir]);
			assert.equal(result.status, 0);
			assert.deepEqual(result.stdout.trim().split('\n').sort(), [
				join(dir, 'a.ts'),
				join(dir, 'nested', 'b.svelte')
			]);
			assert.match(result.stderr, /2 formatted, 1 unchanged/);
			assert.equal(readFileSync(join(dir, 'a.ts'), 'utf-8'), 'const x = 1;\n');
			assert.equal(readFileSync(join(dir, 'nested', 'b.svelte'), 'utf-8'), '<div>x</div>\n');
			assert.equal(readFileSync(join(dir, 'node_modules', 'skip.ts'), 'utf-8'), 'const   y=2');

			// Second run: everything clean, --check passes.
			const check = run_cli(['format', '--check', dir]);
			assert.equal(check.status, 0);
			assert.match(check.stderr, /0 would change, 3 unchanged/);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// a named path's ignore verdict reads its relative path by the PLATFORM's
	// separator, as the native `path_to_rel` does — `\\` is a filename byte on
	// posix, so `a\\b.ts` is one segment a `/a/b.ts` rule cannot match (rel_under
	// once split on both spellings everywhere, and skipped the file quietly)
	it(
		'format keeps a backslash in a named posix file name as one segment',
		{ skip: process.platform === 'win32' },
		() => {
			const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
			try {
				mkdirSync(join(dir, '.git'));
				writeFileSync(join(dir, '.formatignore'), '/a/b.ts\n');
				writeFileSync(join(dir, 'a\\b.ts'), 'const   x=1');
				const result = run_cli(['format', '--check', 'a\\b.ts'], undefined, dir);
				assert.equal(result.status, 1, result.stderr);
				assert.match(result.stdout, /a\\b\.ts/);
				assert.doesNotMatch(result.stderr, /warning/);
			} finally {
				rmSync(dir, { recursive: true, force: true });
			}
		}
	);

	// the changed-path order is Rust's `Path::components()` order: a doubled or `.`
	// step in an argument's spelling is no component, so `t//b/y.ts` sorts as
	// `t/b/y.ts` — after `t/a/x.ts`, where a raw split put the empty component first
	it('format orders reported paths by their normalized components', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			mkdirSync(join(dir, 'a'));
			mkdirSync(join(dir, 'b'));
			writeFileSync(join(dir, 'a', 'x.ts'), 'const x = 1;\n');
			writeFileSync(join(dir, 'b', 'y.ts'), 'const x = 1;\n');
			// each argument keeps its own spelling in the emitted path (a trailing
			// separator is not doubled); only the ORDER reads the normalized components
			for (const [b, listed] of [
				['.//b', './/b/y.ts'],
				['./b/', './b/y.ts'],
				['b/.', 'b/./y.ts']
			]) {
				const result = run_cli(['format', '--list', b, './a'], undefined, dir);
				assert.equal(result.status, 0, result.stderr);
				assert.deepEqual(result.stdout.trimEnd().split('\n'), ['./a/x.ts', listed], b);
			}
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// --list binary contract (read-only, exit codes, flag rejection). *Which*
	// files the ignore files admit is pinned for both CLIs by the shared table
	// in the `discovery parity` suite below; this only covers the --list contract.
	it('format --list is read-only, exits 0 on an empty scope, and rejects --check', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			mkdirSync(join(dir, '.git'));
			writeFileSync(join(dir, '.gitignore'), 'build/\n');
			writeFileSync(join(dir, 'a.ts'), 'const   x=1');
			mkdirSync(join(dir, 'build'));
			writeFileSync(join(dir, 'build', 'out.ts'), 'const x = 1;\n');

			const list = run_cli(['format', '--list', '.'], undefined, dir);
			assert.equal(list.status, 0, list.stderr);
			assert.match(list.stdout, /a\.ts/);
			// --list never writes — the unformatted file is left exactly as-is
			assert.equal(readFileSync(join(dir, 'a.ts'), 'utf-8'), 'const   x=1');

			// an all-ignored target lists nothing and still exits 0
			const empty = run_cli(['format', '--list', 'build'], undefined, dir);
			assert.equal(empty.status, 0, empty.stderr);
			assert.equal(empty.stdout.trim(), '');

			// --list and --check are mutually exclusive
			const both = run_cli(['format', '--list', '--check', '.'], undefined, dir);
			assert.equal(both.status, 2);
			assert.match(both.stderr, /--list and --check/);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// #5 diagnostic parity: the shadow warning (mirrors the native
	// `shadow_warning` text). Non-fatal — stderr only, exit 0, --list
	// stdout stays clean, build/ stays pruned.
	it('format warns when the heuristic prunes a dir an anchored `!` targets', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			// no .git -> heuristic regime; an anchored `!build/keep.ts` is a no-op
			mkdirSync(join(dir, 'build'));
			writeFileSync(join(dir, '.formatignore'), '!build/keep.ts\n');
			writeFileSync(join(dir, 'a.ts'), 'const x = 1;\n');
			writeFileSync(join(dir, 'build', 'keep.ts'), 'const x = 1;\n');

			const list = run_cli(['format', '--list', '.'], undefined, dir);
			assert.equal(list.status, 0, list.stderr);
			assert.match(list.stdout, /a\.ts/);
			assert.doesNotMatch(list.stdout, /keep\.ts/); // build/ still pruned
			assert.match(list.stderr, /build is skipped by tsv's build-output heuristic/);
			// in the file the re-include was written in, anchored and relative to its
			// directory (outside a repo the file itself is named absolutely)
			assert.match(
				list.stderr,
				/\/\.formatignore does nothing; re-include it by adding `!\/build\/`, `\/build\/\*` and `!\/build\/keep\.ts`, in that order, to /
			);

			// a floating `!keep.ts` must NOT warn (targets any depth, not build/)
			writeFileSync(join(dir, '.formatignore'), '!keep.ts\n');
			const floating = run_cli(['format', '--list', '.'], undefined, dir);
			assert.equal(floating.status, 0, floating.stderr);
			assert.doesNotMatch(floating.stderr, /warning:/);

			// the dir-level escape `!build/` re-includes build/: no prune, no warning
			writeFileSync(join(dir, '.formatignore'), '!build/\n');
			const escape = run_cli(['format', '--list', '.'], undefined, dir);
			assert.equal(escape.status, 0, escape.stderr);
			assert.doesNotMatch(escape.stderr, /warning:/);
			assert.match(escape.stdout, /keep\.ts/); // now in scope
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// A directory reached by two walks — as an argument (`.`) and as the preloaded
	// ancestor of another root (`sub`), or under two spellings of one argument — is named
	// by its absolute path in both, so the warning dedupes to one line. The twin of
	// `test_format_overlapping_roots_name_a_shadowed_prettierignore_once` in tests/cli_tests/.
	it('format names a shadowed .prettierignore once across overlapping roots', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			mkdirSync(join(dir, '.git'));
			mkdirSync(join(dir, 'sub'));
			writeFileSync(join(dir, '.formatignore'), 'af.ts\n');
			writeFileSync(join(dir, '.prettierignore'), 'pf.ts\n');
			writeFileSync(join(dir, 'sub', 'keep.ts'), 'const x = 1;\n');
			const expected = `.prettierignore in ${realpathSync(dir)} is shadowed`;
			for (const roots of [
				['.', 'sub'],
				['.', './']
			]) {
				const list = run_cli(['format', '--list', ...roots], undefined, dir);
				assert.equal(list.status, 0, list.stderr);
				const shadowed = list.stderr.split('\n').filter((line) => line.includes('is shadowed'));
				assert.equal(shadowed.length, 1, `${roots.join(' ')}: ${list.stderr}`);
				assert.ok(shadowed[0].includes(expected), `${roots.join(' ')}: ${list.stderr}`);
			}
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// A relative root under a deleted working directory has nothing absolute to resolve
	// against: it is refused rather than walked with no format root, which read no
	// ancestor's ignore files. Linux-only, where `..` still resolves inside a removed
	// directory. The twin of `test_format_relative_root_under_a_deleted_cwd_is_refused`.
	it(
		'format refuses a relative root under a deleted working directory',
		{ skip: process.platform !== 'linux' },
		() => {
			const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
			try {
				mkdirSync(join(dir, '.git'));
				mkdirSync(join(dir, 'a', 'gone'), { recursive: true });
				writeFileSync(join(dir, '.formatignore'), 'a/skip.ts\n');
				writeFileSync(join(dir, 'a', 'skip.ts'), 'const x = 1;\n');
				writeFileSync(join(dir, 'a', 'keep.ts'), 'const x = 1;\n');
				const result = spawnSync(
					'sh',
					[
						'-c',
						'cd a/gone && rmdir ../gone && exec "$0" "$1" format --list ..',
						process.execPath,
						cli_path
					],
					{ encoding: 'utf-8', cwd: dir }
				);
				assert.equal(result.status, 2, result.stderr);
				assert.match(
					result.stderr,
					/^error: \.\.: cannot resolve a relative path: the working directory is unavailable$/m
				);
				assert.doesNotMatch(result.stdout, /skip\.ts/);
			} finally {
				rmSync(dir, { recursive: true, force: true });
			}
		}
	);

	it('format scope is cwd-independent for a non-repo .formatignore', () => {
		const base = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			const proj = join(base, 'proj');
			mkdirSync(join(proj, 'gen'), { recursive: true });
			// no .git -> .formatignore governs from the filesystem root down
			writeFileSync(join(proj, '.formatignore'), 'gen/\n');
			writeFileSync(join(proj, 'src.ts'), 'const x = 1;\n');
			writeFileSync(join(proj, 'gen', 'out.ts'), 'const x = 1;\n');

			// (a) cd into proj and list '.'; (b) from base, list proj by path
			const inside = run_cli(['format', '--list', '.'], undefined, proj);
			const outside = run_cli(['format', '--list', proj], undefined, base);
			for (const [label, out] of [
				['inside', inside],
				['outside', outside]
			] as const) {
				assert.equal(out.status, 0, `${label}: ${out.stderr}`);
				assert.match(out.stdout, /src\.ts/, label);
				assert.doesNotMatch(out.stdout, /out\.ts/, `${label}: gen/ honored regardless of cwd`);
			}
		} finally {
			rmSync(base, { recursive: true, force: true });
		}
	});

	it('format --check exits 1 and leaves files untouched', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			writeFileSync(join(dir, 'a.ts'), 'const   x=1');
			const result = run_cli(['format', '--check', dir]);
			assert.equal(result.status, 1);
			assert.match(result.stderr, /1 would change/);
			assert.equal(readFileSync(join(dir, 'a.ts'), 'utf-8'), 'const   x=1');
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	it('format on a missing path exits 2', () => {
		const result = run_cli(['format', '/nonexistent/tsv-cli-test']);
		assert.equal(result.status, 2);
		assert.match(result.stderr, /not a file or directory/);
	});

	// An explicitly named file is held to the extension check before the ignore files:
	// without it the parser dispatch (no unknown arm) hands a `.json` file
	// to the TypeScript parser, which for a top-level-array JSON *succeeds* and
	// rewrites it into a TS expression statement. Mirrors the native CLI, message
	// and all, via `tsv_discover::unsupported_extension_error`.
	it('format on an explicit file with an unsupported extension exits 2 and writes nothing', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			const json = join(dir, 'list.json');
			writeFileSync(json, '[1,   2,    3]\n');
			const result = run_cli(['format', json]);
			assert.equal(result.status, 2);
			assert.match(result.stderr, /unsupported file extension/);
			assert.match(result.stderr, /\.svelte/);
			assert.equal(readFileSync(json, 'utf-8'), '[1,   2,    3]\n');
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// A directory argument is a scope, not a target: its contents are filtered by
	// the walk, so an unsupported file there is skipped rather than failing the run.
	it('format on a directory skips unsupported extensions instead of failing', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			writeFileSync(join(dir, 'a.ts'), 'const   x=1');
			writeFileSync(join(dir, 'data.json'), '[1,   2,    3]\n');
			const result = run_cli(['format', dir]);
			assert.equal(result.status, 0);
			assert.equal(readFileSync(join(dir, 'a.ts'), 'utf-8'), 'const x = 1;\n');
			assert.equal(readFileSync(join(dir, 'data.json'), 'utf-8'), '[1,   2,    3]\n');
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// any two of a path, --content and --stdin, on every command: one refusal, exit 2
	it('conflicting inputs exit 2 on every command', () => {
		for (const command of ['format', 'parse']) {
			for (const inputs of [
				['--content', 'const x = 1;', 'a.ts'],
				['--stdin', 'a.ts'],
				['--content', 'const x = 1;', '--stdin'],
				['--content', 'const x = 1;', '--stdin', 'a.ts']
			]) {
				const args = [command, ...inputs, '--parser', 'ts'];
				const result = run_cli(args);
				assert.equal(result.status, 2, args.join(' '));
				assert.equal(result.stdout, '', args.join(' '));
				assert.equal(
					result.stderr,
					'Error: --content, --stdin and a file path are exclusive; give one\n',
					args.join(' ')
				);
			}
		}
	});

	it('format --parser with paths exits 2 (paths use extension detection)', () => {
		const result = run_cli(['format', '--parser', 'ts', 'a.ts']);
		assert.equal(result.status, 2);
		assert.match(result.stderr, /applies to --content/);
	});

	it('format --jobs is accepted in path mode', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			writeFileSync(join(dir, 'a.ts'), 'const x = 1;\n');
			const result = run_cli(['format', '--check', '--jobs', '4', dir]);
			assert.equal(result.status, 0);
			assert.match(result.stderr, /0 would change, 1 unchanged/);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// Above `WORKER_FILE_THRESHOLD` the run fans out onto worker threads, so
	// these two drive a tree big enough to cross it. What they assert is that
	// crossing it changes nothing observable: the same sorted stdout, the same
	// summary, the same exit code, and — formatting for real — the same bytes on
	// disk as the single-threaded run. Each side gets its own pristine copy,
	// since formatting in place consumes the tree it measures.
	//
	// The tree size comes from the shipped source rather than a literal, because
	// the whole claim is VACUOUS if it doesn't: parallel and sequential are
	// designed to be indistinguishable from outside, so a tree that quietly fell
	// under a raised threshold would keep passing while testing nothing. Failing
	// to find the constant fails the suite for the same reason.
	//
	// Read lazily, not at suite-registration time: only the `all` variant ships a
	// cli.js, and this block is skipped for the other two only because node:test
	// does not execute a skipped suite's body — which is its behavior, not its
	// contract, and not something a file read should depend on.
	let sizing: { threshold: number; count: number; half: number } | undefined;
	const worker_sizing = (): { threshold: number; count: number; half: number } => {
		if (!sizing) {
			const source = readFileSync(new URL(`../${pkg_dir}/cli.js`, import.meta.url), 'utf-8');
			const match = /const WASM_WORKER_FILE_THRESHOLD = (\d+);/.exec(source);
			assert.ok(
				match,
				'could not read WASM_WORKER_FILE_THRESHOLD out of cli.js — did it get renamed?'
			);
			// even, so the half-unformatted split below lands on a whole number
			const count = 2 * Math.ceil((Number(match[1]) + 1) / 2);
			sizing = { threshold: Number(match[1]), count, half: count / 2 };
		}
		return sizing;
	};

	const worker_tree = (root: string): void => {
		for (let i = 0; i < worker_sizing().count; i++) {
			// half unformatted, half already-formatted, plus one file the parser
			// rejects — so the comparison covers all three outcomes a worker reports
			writeFileSync(
				join(root, `f${i}.ts`),
				i % 2 === 0 ? `const  a${i}=${i}` : `const a${i} = ${i};\n`
			);
		}
		writeFileSync(join(root, 'broken.ts'), 'const bad = ;\n');
	};

	it('format --check over a worker-sized tree matches --jobs 1 exactly', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			worker_tree(dir);
			const one = run_cli(['format', '--check', '--jobs', '1', dir]);
			const many = run_cli(['format', '--check', dir]);
			assert.equal(one.status, 2, one.stderr);
			assert.equal(many.status, one.status);
			assert.equal(many.stdout, one.stdout);
			assert.equal(many.stderr, one.stderr);
			const { half } = worker_sizing();
			assert.match(
				many.stderr,
				new RegExp(`^${half} would change, ${half} unchanged, 1 errors$`, 'm')
			);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// An explicit `--jobs` bypasses the threshold, so this drives the pool on a
	// tree deliberately UNDER it — the arm the default never reaches, and the
	// one that makes calibrating the threshold possible.
	it('format --jobs forces the pool below the threshold, same output', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			for (let i = 0; i < 4; i++) writeFileSync(join(dir, `f${i}.ts`), `const  a${i}=${i}`);
			const one = run_cli(['format', '--check', '--jobs', '1', dir]);
			const many = run_cli(['format', '--check', '--jobs', '4', dir]);
			assert.ok(
				4 < worker_sizing().threshold,
				'this tree must sit under the threshold to test that arm'
			);
			assert.equal(many.status, one.status);
			assert.equal(many.stdout, one.stdout);
			assert.equal(many.stderr, one.stderr);
			assert.match(many.stderr, /4 would change, 0 unchanged/);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// `--jobs 0` is a width, not an opt-out: it clamps to 1 rather than spawning
	// an empty pool. The native CLI's streaming path had escaped that clamp.
	it('format --jobs 0 means --jobs 1', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			writeFileSync(join(dir, 'a.ts'), 'const  x=1');
			const result = run_cli(['format', '--check', '--jobs', '0', dir]);
			assert.equal(result.status, 1, result.stderr);
			assert.match(result.stderr, /1 would change, 0 unchanged$/m);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// The engine's overflow on the main thread, and its recovery. The depth limits keep
	// every accepted input inside a default main thread's stacks, so the overflow is
	// staged on a smaller one: the CLI runs with V8's stack cut to a sliver, where an
	// accepted deep file exhausts V8's native stack — a `RangeError`, which strands the
	// instance a little further down its shadow stack each time, so that a few in a row
	// poison it (the in-process recovery test above shows the chain). Hence the rounds,
	// each a deep file and four ordinary ones, sequentially (`--jobs 1`): each deep file
	// overflows the main thread and is retried in a one-worker pool
	// (`retry_overflowed_files`), whose reserved stack formats it, and every ordinary
	// file after it formats on the recovered main-thread instance. The gate: no error at
	// all, and every file reported.
	const run_cli_small_stack = (args: Array<string>) =>
		spawnSync(process.execPath, ['--stack-size=100', cli_path, ...args], {
			encoding: 'utf-8'
		});
	const deep_file = `x = ${'['.repeat(250)}1${']'.repeat(250)};\n`;

	// The poisoning-trap recovery gate, both paths. The depth limits keep every accepted
	// input inside the module's shadow stack, so the trap is staged on a smaller one: a
	// copy of the package whose shadow stack is cut to an eighth (`stage_small_stack_package`),
	// where the accepted deep file traps every time — on the main thread and in a pool
	// worker alike, since the shadow stack is the module's own, whatever thread runs it —
	// and an ordinary file still formats. Before `reinstantiate`, the sequential path (the
	// default under the threshold — every ordinary repo) then reported EVERY later file as
	// a bogus `memory access out of bounds`; the parallel path was only saved by whichever
	// files the healthy workers happened to drain first (measured racy: 4–39 spurious
	// errors on a 41-file tree). The deep file sorts first so a recovery regression poisons
	// the entire rest of the run — the loudest possible failure. The gate: exactly one
	// error, naming the deep file and the reinstantiation, and every other file still
	// formats.
	const trap_tree = (root: string): number => {
		writeFileSync(join(root, 'a_deep.ts'), deep_file);
		for (let i = 0; i < 6; i++) writeFileSync(join(root, `f${i}.ts`), `const  x${i}=${i}\n`);
		return 6;
	};
	const assert_trap_contained = (result: ReturnType<typeof run_cli>, ordinary: number): void => {
		assert.equal(result.status, 2, result.stderr);
		const error_lines = result.stderr.split('\n').filter((l) => l.startsWith('error: '));
		assert.equal(error_lines.length, 1, result.stderr);
		assert.match(error_lines[0], /a_deep\.ts: .*\(WASM engine trapped and was reinstantiated\)/);
		assert.match(
			result.stderr,
			new RegExp(`^${ordinary} would change, 0 unchanged, 1 errors$`, 'm')
		);
	};

	for (const [path, jobs] of [
		['sequential', '1'],
		['worker', '2']
	] as const) {
		it(`format contains a poisoning trap to the deep file (${path} path)`, () => {
			const staged = stage_small_stack_package(pkg_dir);
			const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
			try {
				const ordinary = trap_tree(dir);
				const result = spawnSync(
					process.execPath,
					[join(staged, 'cli.js'), 'format', '--check', '--jobs', jobs, dir],
					{ encoding: 'utf-8' }
				);
				assert_trap_contained(result, ordinary);
			} finally {
				rmSync(dir, { recursive: true, force: true });
				rmSync(staged, { recursive: true, force: true });
			}
		});
	}

	// The precondition the two tests below rest on, proved rather than assumed: on that
	// stack the deep file does overflow the main thread, as a `RangeError`. Without it
	// both would pass vacuously — every file formatting on the main thread, no retry run.
	const assert_deep_file_overflows_small_stack = (): void => {
		const index = pathToFileURL(join(repo_root, pkg_dir, 'index.js')).href;
		const probe = spawnSync(
			process.execPath,
			[
				'--stack-size=100',
				'--input-type=module',
				'--eval',
				`const tsv = await import(${JSON.stringify(index)});
try {
	tsv.format_typescript(${JSON.stringify(deep_file)});
	console.log('formatted');
} catch (error) {
	console.log(error.constructor.name);
}`
			],
			{ encoding: 'utf-8' }
		);
		assert.equal(probe.status, 0, probe.stderr);
		assert.equal(
			probe.stdout.trim(),
			'RangeError',
			'the deep file must overflow the main thread on the small stack'
		);
	};

	it('format recovers the engine after a main-thread overflow', () => {
		assert_deep_file_overflows_small_stack();
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			const rounds = 12;
			for (let r = 0; r < rounds; r++) {
				const round = String(r).padStart(2, '0');
				writeFileSync(join(dir, `r${round}_a_deep.ts`), deep_file);
				for (let f = 0; f < 4; f++) {
					writeFileSync(join(dir, `r${round}_b${f}.ts`), `const  x${f}=${f}\n`);
				}
			}
			const result = run_cli_small_stack(['format', '--check', '--jobs', '1', dir]);
			const error_lines = result.stderr.split('\n').filter((l) => l.startsWith('error: '));
			assert.deepEqual(error_lines, [], result.stderr);
			assert.equal(result.status, 1, result.stderr);
			assert.match(result.stderr, new RegExp(`^${rounds * 5} would change, 0 unchanged$`, 'm'));
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// A file deep enough to overflow the main thread's stack but not a pool worker's gets
	// one verdict on both routes: the sequential route retries it in a worker
	// (`retry_overflowed_files`), so whether it formats does not turn on how many OTHER
	// files its tree holds — which route the default takes.
	it('format gives a deep file the same verdict on the sequential and worker routes', () => {
		assert_deep_file_overflows_small_stack();
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			writeFileSync(join(dir, 'deep.ts'), deep_file);
			writeFileSync(join(dir, 'small.ts'), 'const  x=1\n');
			for (const jobs of ['1', '2']) {
				const result = run_cli_small_stack(['format', '--check', '--jobs', jobs, dir]);
				assert.equal(result.status, 1, `--jobs ${jobs}: ${result.stderr}`);
				assert.match(result.stderr, /^2 would change, 0 unchanged$/m, `--jobs ${jobs}`);
			}
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// The dying-worker accounting rests on one mechanism: a worker that throws
	// mid-run still posts what it finished (`run_format_worker`'s finally), and the
	// pool settles a worker on its 'exit', which Node emits only after delivering
	// every message the worker posted, so the main thread's unfilled-slot sweep
	// lands only on genuinely unformatted files. Node orders the batch against
	// 'exit' and NOT against 'error' (the uncaught throw reaches the parent on
	// another channel), so this grades the batch against 'exit' and only requires
	// the 'error'. No file content can kill a worker mid-claim any more —
	// `format_one` catches everything, traps included (recovered above), and a heap
	// OOM is process-fatal, not worker-scoped — so the contract is pinned here at
	// the protocol level instead: cli.js is spawned AS a worker with a workerData
	// whose cursor `Atomics.add` rejects, and the batch (empty — the throw lands
	// before the first claim) must arrive before the exit does.
	it('a dying worker posts its batch before the exit event (finally contract)', async () => {
		const events: Array<string> = [];
		await new Promise<void>((resolve, reject) => {
			const worker = new Worker(new URL(`../${pkg_dir}/cli.js`, import.meta.url), {
				workerData: {
					wasm_module: node_entry.wasm_module,
					files: ['never-read.ts'],
					check: true,
					cursor: { broken: true }
				}
			});
			const timer = setTimeout(() => reject(new Error('worker neither posted nor died')), 30_000);
			worker.on('message', (results) => {
				assert.deepEqual(results, []);
				events.push('message');
			});
			worker.on('error', () => events.push('error'));
			worker.on('exit', () => {
				events.push('exit');
				clearTimeout(timer);
				resolve();
			});
		});
		// the batch precedes the exit; the error may land on either side of the batch
		assert.deepEqual(
			events.filter((event) => event !== 'error'),
			['message', 'exit']
		);
		assert.equal(events.filter((event) => event === 'error').length, 1);
	});

	it('format in place over a worker-sized tree writes what --jobs 1 writes', () => {
		const one_dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		const many_dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			worker_tree(one_dir);
			worker_tree(many_dir);
			const one = run_cli(['format', '--jobs', '1', one_dir]);
			const many = run_cli(['format', many_dir]);
			assert.equal(one.status, 2, one.stderr);
			assert.equal(many.status, one.status);
			assert.equal(many.stdout.replaceAll(many_dir, ''), one.stdout.replaceAll(one_dir, ''));
			assert.equal(many.stderr.replaceAll(many_dir, ''), one.stderr.replaceAll(one_dir, ''));
			for (let i = 0; i < worker_sizing().count; i++) {
				assert.equal(
					readFileSync(join(many_dir, `f${i}.ts`), 'utf-8'),
					readFileSync(join(one_dir, `f${i}.ts`), 'utf-8'),
					`f${i}.ts differs between the parallel and single-threaded runs`
				);
			}
		} finally {
			rmSync(one_dir, { recursive: true, force: true });
			rmSync(many_dir, { recursive: true, force: true });
		}
	});

	// A pool whose every worker dies before claiming a file — a torn install whose
	// worker-side entry throws on import — leaves the shared cursor unmoved, so no
	// file was touched: this thread formats them all rather than sweeping each one
	// into an error, and says why once (the warning carries each DISTINCT death, and
	// both workers die the same way). Staged as a copy of the package with a broken
	// `worker.js`, which only a worker imports; the main thread binds `./index.js`.
	it('format falls back to one thread when no format worker ran', () => {
		const pkg_copy = mkdtempSync(join(tmpdir(), 'tsv-torn-worker-'));
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			cpSync(fileURLToPath(new URL(`../${pkg_dir}`, import.meta.url)), pkg_copy, {
				recursive: true
			});
			writeFileSync(join(pkg_copy, 'worker.js'), "throw new Error('torn worker entry');\n");
			writeFileSync(join(dir, 'a.ts'), 'const  x=1');
			writeFileSync(join(dir, 'b.ts'), 'const  y=2');
			const result = spawnSync(
				process.execPath,
				[join(pkg_copy, 'cli.js'), 'format', '--check', '--jobs', '2', dir],
				{ encoding: 'utf-8' }
			);
			assert.equal(result.status, 1, result.stderr);
			assert.match(
				result.stderr,
				/^warning: no format worker ran \(torn worker entry\); formatting on one thread$/m
			);
			assert.doesNotMatch(result.stderr, /format worker failed/);
			assert.match(result.stderr, /^2 would change, 0 unchanged$/m);
		} finally {
			rmSync(pkg_copy, { recursive: true, force: true });
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// An engine that fails to load on the main thread is an error, exit 2 — never the
	// uncaught throw's 1, which `--check` reads as would-change. Staged as a copy of the
	// package whose `.wasm` is not a module, so `./index.js`'s compile throws.
	it('an engine that fails to load is an error, exit 2', () => {
		const pkg_copy = mkdtempSync(join(tmpdir(), 'tsv-torn-wasm-'));
		try {
			cpSync(fileURLToPath(new URL(`../${pkg_dir}`, import.meta.url)), pkg_copy, {
				recursive: true
			});
			writeFileSync(join(pkg_copy, 'tsv_wasm_bg.wasm'), 'not a wasm module');
			const result = spawnSync(
				process.execPath,
				[
					join(pkg_copy, 'cli.js'),
					'format',
					'--check',
					'--content',
					'const  x=1',
					'--parser',
					'ts'
				],
				{ encoding: 'utf-8' }
			);
			assert.equal(result.status, 2, result.stderr);
			assert.equal(result.stdout, '');
			assert.match(result.stderr, /^Error: \S/);
			assert.doesNotMatch(result.stderr, /^\s+at /m, 'no stack trace');
		} finally {
			rmSync(pkg_copy, { recursive: true, force: true });
		}
	});

	/** The logical CPU count both bins size `--jobs` by — Rust's `available_parallelism`, the
	 * affinity mask capped by the cgroup CPU quota in whole cores, floored at one. Node's
	 * `availableParallelism()` is libuv's count, which applies the quota only on a host whose
	 * `/proc/self/cgroup` opens with the v2 entry (a hybrid host listing a v1 controller first
	 * reads none), so the quota is applied here as well, read straight from cgroup v2's
	 * `cpu.max` — the smallest whole-core quota from this process's cgroup up to the mount,
	 * the levels std reads. A v1-only `cpu` controller is not read: under a v1 quota a row
	 * graded against this fails, its warning naming another ceiling than the one expected. */
	const logical_cpus = (): number =>
		Math.max(1, Math.min(availableParallelism(), cgroup_v2_quota_cores()));

	/** The smallest whole-core cgroup v2 CPU quota over this process's cgroup and its
	 * ancestors, `Infinity` where none applies (no v2 entry, no `cpu.max` file, `max`). */
	const cgroup_v2_quota_cores = (): number => {
		let entries: string;
		try {
			entries = readFileSync('/proc/self/cgroup', 'utf-8');
		} catch {
			return Infinity;
		}
		const v2 = entries.split('\n').find((line) => line.startsWith('0::'));
		if (v2 === undefined) return Infinity;
		const mount = '/sys/fs/cgroup';
		let smallest = Infinity;
		for (let dir = join(mount, v2.slice(3)); dir.startsWith(mount); dir = dirname(dir)) {
			let limit: string | undefined;
			let period: string | undefined;
			try {
				[limit, period] = readFileSync(join(dir, 'cpu.max'), 'utf-8').trim().split(' ');
			} catch {
				// the root cgroup has no `cpu.max`; a level without the controller enabled neither
			}
			if (limit !== undefined && limit !== 'max' && Number(period) > 0) {
				smallest = Math.min(smallest, Math.floor(Number(limit) / Number(period)));
			}
			if (dir === mount) break;
		}
		return smallest;
	};

	/** `MAX_WORKERS_PER_LOGICAL_CPU` as cli.js spells it (the row below gates it
	 * against `cli/stack.rs`). */
	const MAX_WORKERS_PER_LOGICAL_CPU_JS = (): number => {
		const source = readFileSync(new URL(`../${pkg_dir}/cli.js`, import.meta.url), 'utf-8');
		const match = /const MAX_WORKERS_PER_LOGICAL_CPU = (\d+);/.exec(source);
		assert.ok(
			match,
			'could not read MAX_WORKERS_PER_LOGICAL_CPU out of cli.js — did it get renamed?'
		);
		return Number(match[1]);
	};

	// An explicit `--jobs` past the machine ceiling — the native CLI's
	// `4 × logical`, restated in cli.js as MAX_WORKERS_PER_LOGICAL_CPU — is
	// clamped with the native CLI's warning rather than obeyed, so the mirror
	// refuses the same numbers the native CLI refuses.
	it('format --jobs above the machine ceiling warns and clamps', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			writeFileSync(join(dir, 'a.ts'), 'const  x=1');
			const result = run_cli(['format', '--check', '--jobs', '100000', dir]);
			const source = readFileSync(new URL(`../${pkg_dir}/cli.js`, import.meta.url), 'utf-8');
			const match = /const MAX_WORKERS_PER_LOGICAL_CPU = (\d+);/.exec(source);
			assert.ok(
				match,
				'could not read MAX_WORKERS_PER_LOGICAL_CPU out of cli.js — did it get renamed?'
			);
			// cli.js restates the native constant by hand (`cli/stack.rs`); this is
			// the gate that keeps the two spellings from drifting.
			const rust = readFileSync(
				new URL('../crates/tsv_cli/src/cli/stack.rs', import.meta.url),
				'utf-8'
			);
			const rust_match = /^const MAX_WORKERS_PER_LOGICAL_CPU: usize = (\d+);/m.exec(rust);
			assert.ok(
				rust_match,
				'could not read MAX_WORKERS_PER_LOGICAL_CPU out of cli/stack.rs — did it get renamed?'
			);
			assert.equal(
				Number(match[1]),
				Number(rust_match[1]),
				'cli.js and cli/stack.rs must state the same --jobs ceiling'
			);
			const ceiling = Number(match[1]) * logical_cpus();
			assert.equal(result.status, 1, result.stderr);
			assert.match(
				result.stderr,
				new RegExp(`^warning: --jobs 100000 exceeds this machine's ceiling; using ${ceiling}$`, 'm')
			);
			assert.match(result.stderr, /1 would change, 0 unchanged$/m);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// The warning restates the number argh prints — the parsed `usize` — so a `+`
	// or leading zeros drop out, and the digits are EXACT past 2^53, where a Number
	// would round `18446744073709551615` to `…552000` (`clamp_worker_count` compares
	// and prints a BigInt for exactly this). And the clamp runs ahead of discovery, as
	// the native pool is sized before the walk: the warning precedes the discovery
	// diagnostics and fires on an empty scope, where `--list` never warns at all.
	it('format --jobs clamp prints the parsed digits, ahead of discovery', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			writeFileSync(join(dir, 'a.ts'), 'const x = 1;\n');
			const ceiling = MAX_WORKERS_PER_LOGICAL_CPU_JS() * logical_cpus();
			for (const [raw, printed] of [
				['+0100000', '100000'],
				['18446744073709551615', '18446744073709551615']
			]) {
				const result = run_cli(['format', '--check', '--jobs', raw, dir]);
				assert.equal(result.status, 0, result.stderr);
				assert.match(
					result.stderr,
					new RegExp(
						`^warning: --jobs ${printed} exceeds this machine's ceiling; using ${ceiling}$`,
						'm'
					),
					`--jobs ${raw}: ${result.stderr}`
				);
			}
			// an empty scope still warns, and the warning comes first
			const empty = mkdtempSync(join(tmpdir(), 'tsv-cli-test-empty-'));
			try {
				const result = run_cli(['format', '--jobs', '100000', empty]);
				assert.equal(result.status, 2, result.stderr);
				const warning_at = result.stderr.indexOf('warning: --jobs 100000 exceeds');
				const error_at = result.stderr.indexOf('Error: No files to format');
				assert.ok(warning_at !== -1, `no clamp warning on an empty scope: ${result.stderr}`);
				assert.ok(error_at !== -1, result.stderr);
				assert.ok(warning_at < error_at, `the clamp warns after discovery: ${result.stderr}`);
				// `--list` sizes no pool, so a width there is refused outright, never clamped
				const listed = run_cli(['format', '--list', '--jobs', '100000', empty]);
				assert.equal(listed.status, 2, listed.stderr);
				assert.doesNotMatch(listed.stderr, /exceeds this machine's ceiling/);
				assert.match(listed.stderr, /--jobs applies to formatting/);
			} finally {
				rmSync(empty, { recursive: true, force: true });
			}
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// cli.js reserves the native CLI's thread stack in every pool worker, restated by hand
	// (`WORKER_STACK_SIZE_MB`); this keeps the two spellings from drifting.
	it('the pool worker stack restates the native STACK_SIZE', () => {
		const source = readFileSync(new URL(`../${pkg_dir}/cli.js`, import.meta.url), 'utf-8');
		const js = /const WORKER_STACK_SIZE_MB = (\d+);/.exec(source);
		assert.ok(js, 'could not read WORKER_STACK_SIZE_MB out of cli.js — did it get renamed?');
		const rust = readFileSync(new URL('../crates/tsv_lang/src/stack.rs', import.meta.url), 'utf-8');
		const native = /pub const STACK_SIZE: usize = (\d+) \* 1024 \* 1024;/.exec(rust);
		assert.ok(native, "could not read STACK_SIZE out of tsv_lang's stack.rs — did it get renamed?");
		assert.equal(
			Number(js[1]),
			Number(native[1]),
			"cli.js and tsv_lang's stack.rs must reserve the same stack"
		);
	});

	// Under a cgroup CPU quota the ceiling follows the quota, as the native CLI's
	// `available_parallelism` does: a 200% quota is two cores. A runtime's
	// `availableParallelism()` may or may not apply the quota, so cli.js reads it itself
	// (`cgroup_cpu_quota`), and this row grades the ceiling under the quota either way.
	// Imposing a quota takes a user systemd instance, which CI runners lack — the row skips
	// there and runs on a developer machine.
	it(
		'format --jobs ceiling follows a cgroup CPU quota',
		{
			skip:
				process.platform !== 'linux' ||
				spawnSync('systemd-run', ['--user', '--scope', '-q', 'true']).status !== 0
		},
		() => {
			const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
			try {
				writeFileSync(join(dir, 'a.ts'), 'const  x=1');
				const result = spawnSync(
					'systemd-run',
					[
						'--user',
						'--scope',
						'-q',
						'-p',
						'CPUQuota=200%',
						process.execPath,
						cli_path,
						'format',
						'--check',
						'--jobs',
						'100000',
						dir
					],
					{ encoding: 'utf-8' }
				);
				const ceiling = MAX_WORKERS_PER_LOGICAL_CPU_JS() * Math.min(logical_cpus(), 2);
				assert.equal(result.status, 1, result.stderr);
				assert.match(
					result.stderr,
					new RegExp(
						`^warning: --jobs 100000 exceeds this machine's ceiling; using ${ceiling}$`,
						'm'
					)
				);
			} finally {
				rmSync(dir, { recursive: true, force: true });
			}
		}
	);

	it('format --jobs with --content exits 2 (path mode only)', () => {
		const result = run_cli([
			'format',
			'--jobs',
			'4',
			'--content',
			'const x = 1;',
			'--parser',
			'ts'
		]);
		assert.equal(result.status, 2);
		assert.match(result.stderr, /--jobs applies to file paths/);
	});

	it('format --jobs with a non-integer value exits 2 (argument-parsing error)', () => {
		const result = run_cli(['format', '--jobs', 'many', 'a.ts']);
		assert.equal(result.status, 2);
		assert.ok(
			result.stderr.includes(
				"Error parsing option '--jobs' with value 'many': invalid digit found in string"
			),
			result.stderr
		);
	});

	it('format on a trailing-slash root reports single-slash paths (PathBuf::push parity)', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			writeFileSync(join(dir, 'a.ts'), 'const   x=1');
			const result = run_cli(['format', '--check', `${dir}/`]);
			assert.equal(result.status, 1);
			assert.equal(result.stdout, `${dir}/a.ts\n`);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	it('format dedupes overlapping root spellings by canonical path', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			writeFileSync(join(dir, 'a.ts'), 'const   x=1');
			// the same file via a relative traversal ('.') and an absolute explicit arg
			const result = run_cli(['format', '.', join(dir, 'a.ts')], undefined, dir);
			assert.equal(result.status, 0);
			assert.match(result.stderr, /1 formatted, 0 unchanged/);
			assert.equal(result.stdout.trim().split('\n').length, 1);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// An explicit file arg is held to the extension check first — traversal filters an
	// unsupported file out of scope, the explicit arg is an argument error — and then
	// to the ignore files, which bound it as they bound the walk: an excluded one is
	// skipped with a warning, untouched, and a run whose every argument was such a file
	// exits 0. Mirrors the native CLI.
	//
	// A deliberate hand-mirrored pair with tests/cli_tests/ — one of the two the shared
	// table cannot take, both for the same reason. That runner invokes `format --list`,
	// where an empty scope is a valid answer that exits 0, while what these pin is the
	// FORMAT ACTION's exit code: 0 here when every argument was an excluded file, and 2
	// with nothing written for the other one, the unsupported-extension refusal above
	// (whose discovery half the table does hold, as an `error` case). The table took the
	// pairs that were purely about the walk once it grew a multi-argument case; widening it
	// to drive the writing action would mix the walk's question with the command's, so
	// these two stay — visibly, rather than as silent second copies.
	it('format holds an explicit file arg to the extension check, then to the ignore files', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			writeFileSync(join(dir, 'a.txt'), 'const   x=1');
			// traversal skips it (no supported extension)…
			const traversed = run_cli(['format', dir]);
			assert.equal(traversed.status, 2);
			assert.match(traversed.stderr, /No files to format/);
			// …and naming it is an argument error, not a TypeScript parse
			const explicit = run_cli(['format', join(dir, 'a.txt')]);
			assert.equal(explicit.status, 2);
			assert.match(explicit.stderr, /unsupported file extension/);
			assert.equal(readFileSync(join(dir, 'a.txt'), 'utf-8'), 'const   x=1');

			// the ignore files bound it as they bound the walk: a named file a .formatignore
			// rule excludes is skipped quietly and left untouched, and a run whose every
			// argument was such a file is not the empty-run error…
			writeFileSync(join(dir, '.formatignore'), 'b.ts\ngen*/\n');
			writeFileSync(join(dir, 'b.ts'), 'const   x=1');
			const ignored = run_cli(['format', join(dir, 'b.ts')]);
			assert.equal(ignored.status, 0);
			assert.doesNotMatch(ignored.stderr, /warning/);
			assert.equal(readFileSync(join(dir, 'b.ts'), 'utf-8'), 'const   x=1');
			// …beside a file that formats, the run is the ordinary one…
			writeFileSync(join(dir, 'c.ts'), 'const   x=1');
			const mixed = run_cli(['format', join(dir, 'b.ts'), join(dir, 'c.ts')]);
			assert.equal(mixed.status, 0);
			assert.equal(readFileSync(join(dir, 'c.ts'), 'utf-8'), 'const x = 1;\n');
			assert.equal(readFileSync(join(dir, 'b.ts'), 'utf-8'), 'const   x=1');
			// …and a directory the rules exclude is still the empty-run error, warned with the
			// rule's file
			const gen = mkdtempSync(join(dir, 'gen'));
			writeFileSync(join(gen, 'd.ts'), 'const   x=1');
			const excluded_dir = run_cli(['format', gen]);
			assert.equal(excluded_dir.status, 2);
			assert.match(
				excluded_dir.stderr,
				/\.formatignore, so nothing under it is formatted; narrow or negate that rule to format it/
			);
			assert.match(excluded_dir.stderr, /No files to format/);
			assert.equal(readFileSync(join(gen, 'd.ts'), 'utf-8'), 'const   x=1');
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	// Two ignore behaviors have no test here — one ignore scope moved across file
	// arguments, and a named path reading no ignore file inside an excluded directory —
	// since the SHARED table holds them (tests/discovery/scenarios.json, the
	// file_arguments_share_one_scope_moved_per_directory and
	// explicit_path_reads_no_ignore_file_inside_an_excluded_directory scenarios), for all
	// three walkers from one place. A hand-mirrored pair, one test here and one in
	// tests/cli_tests/, is the drift that table exists to remove.

	it('parse --content prints compact JSON with trailing newline', () => {
		const result = run_cli(['parse', '--content', 'const x = 1;', '--parser', 'typescript']);
		assert.equal(result.status, 0);
		assert.ok(result.stdout.endsWith('\n'));
		assert.equal(JSON.parse(result.stdout).type, 'Program');
	});

	it('parse --pretty prints tab-indented JSON', () => {
		const result = run_cli(['parse', '--pretty', '--content', 'const x = 1;', '--parser', 'ts']);
		assert.equal(result.status, 0);
		assert.match(result.stdout, /^\{\n\t"type": "Program",\n/);
	});

	it('parse a file detects the parser from the extension', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			writeFileSync(join(dir, 'a.svelte'), '<div>x</div>');
			const result = run_cli(['parse', join(dir, 'a.svelte')]);
			assert.equal(result.status, 0);
			assert.equal(JSON.parse(result.stdout).type, 'Root');
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	it('parse --parser overrides the file extension', () => {
		const dir = mkdtempSync(join(tmpdir(), 'tsv-cli-test-'));
		try {
			writeFileSync(join(dir, 'data.ts'), '<div>x</div>');
			const result = run_cli(['parse', '--parser', 'svelte', join(dir, 'data.ts')]);
			assert.equal(result.status, 0);
			assert.equal(JSON.parse(result.stdout).type, 'Root');
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	it('parse on invalid syntax exits 1', () => {
		const result = run_cli(['parse', '--content', 'const =', '--parser', 'ts']);
		assert.equal(result.status, 1);
		assert.match(result.stderr, /Parse error/);
	});

	it('parse rejects a second positional', () => {
		const result = run_cli(['parse', 'a.ts', 'b.ts']);
		assert.equal(result.status, 2);
		assert.match(result.stderr, /Unrecognized argument/);
	});

	it('no command refuses as argh does and exits 2', () => {
		const result = run_cli([]);
		assert.equal(result.status, 2);
		assert.match(result.stderr, /^One of the following subcommands must be present:/);
	});

	it('--help exits 0', () => {
		const result = run_cli(['--help']);
		assert.equal(result.status, 0);
		assert.match(result.stdout, /Usage: tsv/);
	});

	it('--version prints the package version in the native shape', () => {
		const result = run_cli(['--version']);
		assert.equal(result.status, 0, result.stderr);
		const pkg = JSON.parse(
			readFileSync(new URL(`../${pkg_dir}/package.json`, import.meta.url), 'utf-8')
		);
		assert.equal(result.stdout, `tsv ${pkg.version}\n`);
	});

	// a subcommand takes no --version: argh's unrecognized-argument refusal, as the native
	// CLI prints it (`tests/cli_tests/top_level.rs`)
	it('format --version is refused as argh refuses it and exits 2', () => {
		const result = run_cli(['format', '--version']);
		assert.equal(result.status, 2);
		assert.equal(result.stdout, '');
		assert.match(result.stderr, /^Unrecognized argument: --version\n/);
	});

	it('help subcommand exits 0 (mirrors argh)', () => {
		const result = run_cli(['help', 'format']);
		assert.equal(result.status, 0);
		assert.match(result.stdout, /Usage: tsv format/);
	});
});

// `tsv strip` over the shipped cli.js — the `all` variant is the only one shipping it. The
// native CLI holds the same rows in `tests/cli_tests/strip.rs`, and
// `scripts/test_napi_npm.ts` holds the two bins to one another.
if (variant === 'all') {
	const strip_cli_path = fileURLToPath(new URL(`../${pkg_dir}/cli.js`, import.meta.url));
	register_strip_cli_suite(`cli.js: ${pkg_dir}`, (args, stdin, cwd) =>
		spawnSync(process.execPath, [strip_cli_path, ...args], { encoding: 'utf-8', input: stdin, cwd })
	);
}

// Discovery parity — the wasm-package consumer of the shared scenario table
// (see `scripts/discovery_parity_suite.ts`; `scripts/test_napi_npm.ts` runs the
// same suite over the native package's cli.js). The `all` variant is the only
// one shipping cli.js.
register_discovery_parity_suite(
	`discovery parity (cli.js): ${pkg_dir}`,
	fileURLToPath(new URL(`../${pkg_dir}/cli.js`, import.meta.url)),
	{ skip: variant !== 'all' }
);
