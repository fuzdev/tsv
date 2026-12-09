/**
 * Node.js tests for the built tsv_napi addon — the real N-API JS boundary.
 *
 * The in-crate `cargo test` (crates/tsv_napi/src/lib.rs) drives the plain Rust
 * functions the `#[napi]` macro wraps; it does NOT exercise the marshalling
 * layer napi-rs generates (the JS string ↔ Rust `String` conversion, the `Env`-built
 * failure object RETURNED in a product's place, and the `napi::Error` → *thrown* JS error
 * path). This script closes that gap: it loads the built cdylib as an N-API addon and
 * asserts a format, a tape parse, a returned failure and a thrown error across the
 * actual JS boundary — the surface a Node/Bun consumer (and the bench's Node runner) hits.
 *
 * Runs under Node (not Deno) on purpose — it validates the addon in the runtime
 * its consumers use. Node's native type stripping executes the `.ts` directly
 * (requires Node >= 22.18; erasable syntax only).
 *
 * Usage: node --test scripts/test_napi.ts   (or `npm run test:napi`)
 * Prerequisite: npm run build:napi:probe (the `napi` profile — release +
 * unwind — with the test-only `panic_probe` feature, whose export drives the
 * panic-contract test below). Also runs against a plain `build:napi` artifact
 * (the shipped shape, no probe): the contract test then reports as skipped.
 *
 * Two host-level contracts live here that no in-crate test can reach: the panic
 * contract (a Rust panic must throw, not abort) and the THREADING contract (the
 * addon must load in a worker thread, and its thread-local stores and doc arena must
 * stay thread-local under concurrency). Both are properties of the shipped artifact
 * rather than of the engine, which is why they are asserted at this boundary.
 */

import { describe, it } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { Worker } from 'node:worker_threads';
import {
	is_tsv_crash,
	NAPI_PANIC_PROBE_MESSAGE
} from '../benches/js/lib/divergence/panic_errors.ts';
import type { NapiAddon } from '../benches/js/lib/napi.ts';
import { napi_library_path } from '../benches/js/lib/tsv_artifacts.ts';
import { create_locator } from '../crates/tsv_wasm/npm/locations.js';
import { create_tape_parse } from '../crates/tsv_wasm/npm/tape_engine.js';

const lib_path = napi_library_path('napi');
if (!existsSync(lib_path)) {
	console.error(`tsv_napi addon not found at ${lib_path}. Run 'npm run build:napi' first.`);
	process.exit(1);
}

// `process.dlopen` loads a native addon from any path/extension into the passed
// module's `exports` — the supported way to load a `.so`/`.dylib` not named `.node`.
const mod: { exports: NapiAddon } = { exports: {} as NapiAddon };
process.dlopen(mod, lib_path);
const addon = mod.exports;

/** The addon's TypeScript parse through the tape route the loader's `./parse` entry takes:
 * the raw tape decoded into the span-only tree. */
const parse_typescript = (source: string): any => {
	const result = create_tape_parse({ typescript: addon.parse_tape_typescript }).typescript!(
		source
	) as { ok: boolean; ast?: any };
	assert.equal(result.ok, true);
	return result.ast;
};

describe('tsv_napi addon (real N-API JS boundary)', () => {
	it('format_typescript normalizes across the boundary', () => {
		assert.equal(addon.format_typescript('const   x=1'), 'const x = 1;\n');
	});

	it('format_css normalizes', () => {
		assert.equal(addon.format_css('a{color:red}'), 'a {\n\tcolor: red;\n}\n');
	});

	it('format_svelte normalizes', () => {
		assert.equal(addon.format_svelte('<div   >x</div   >'), '<div>x</div>\n');
	});

	it('parse_tape_typescript returns a tape the host decodes', () => {
		assert.equal(parse_typescript('const x = 1;').type, 'Program');
	});

	it('compiles no bench-only parse_internal_* (the `bench` feature, which no build here passes)', () => {
		for (const language of ['typescript', 'svelte', 'css'] as const) {
			assert.equal(addon[`parse_internal_${language}`], undefined, language);
		}
	});

	it("a parse failure is RETURNED as {ok: false, error}, its span a wire node's", () => {
		// the contract the npm facade hands back as it is (`crates/tsv_wasm/npm/api.js`), the
		// same shape the WASM engine builds. The format call's source holds a CRLF: its span
		// is still the caller's source's
		const cases: [() => unknown, string, number][] = [
			[() => addon.parse_tape_typescript('let a;\nconst = ;'), 'let a;\nconst = ;', 13],
			[() => addon.format_typescript('let a;\r\nconst = ;'), 'let a;\r\nconst = ;', 14]
		];
		for (const [call, source, start] of cases) {
			const result = call() as any;
			assert.deepEqual(Object.keys(result), ['ok', 'error']);
			assert.equal(result.ok, false);
			const { error } = result;
			assert.ok(!(error instanceof Error), 'a plain object, no Error built');
			assert.deepEqual(Object.keys(error), ['kind', 'message', 'frame', 'start', 'end', 'loc']);
			assert.deepEqual(error, {
				kind: 'parse',
				message: error.message,
				frame: '2:7 const = ;\n          ^ here',
				start,
				end: start,
				loc: { start: { line: 2, column: 6 }, end: { line: 2, column: 6 } }
			});
			assert.ok(!error.message.includes('\n'), error.message);
			assert.deepEqual(create_locator(source, { language: 'typescript' }).loc_of(error), error.loc);
		}
		// a format's refusal of a source that parses: the CR's span, kind 'refused'
		const refused = addon.format_svelte('<div // c\rclass="x"\n>hi</div>\n') as any;
		assert.equal(refused.ok, false);
		assert.deepEqual(Object.keys(refused.error), [
			'kind',
			'message',
			'frame',
			'start',
			'end',
			'loc'
		]);
		assert.deepEqual(
			[refused.error.kind, refused.error.start, refused.error.end, refused.error.loc],
			['refused', 9, 10, { start: { line: 1, column: 9 }, end: { line: 1, column: 10 } }]
		);
		assert.match(refused.error.message, /^Lone carriage return/);
		// a source past the depth limits: its own kind, a point
		const deep = `x = ${'['.repeat(300)}${']'.repeat(300)};`;
		for (const too_deep of [
			addon.parse_tape_typescript(deep),
			addon.format_typescript(deep)
		] as any[]) {
			assert.equal(too_deep.ok, false);
			assert.equal(too_deep.error.kind, 'too_deep');
			assert.equal(too_deep.error.end, too_deep.error.start);
		}
		// an argument refusal still THROWS, with no own keys (no napi-rs `code`, which the wasm
		// engine's errors lack too)
		assert.throws(
			() => addon.parse_tape_css('a {}', 'script'),
			(e: any) => e instanceof Error && Object.keys(e).length === 0,
			'a source type on CSS must throw, with no own keys'
		);
	});

	it('multibyte content survives the JS-string marshalling boundary', () => {
		const src = "const x = '€🦀';\n";
		const formatted = addon.format_typescript(src) as string;
		assert.ok(formatted.includes('€🦀'), `multibyte content lost: ${formatted}`);
		// Re-formatting is stable (idempotent) across the boundary.
		assert.equal(addon.format_typescript(formatted), formatted);
	});

	// The panic contract: every export catches a panic in its body and the addon
	// builds with the unwinding `napi` profile, so a Rust panic — always a tsv
	// bug — must surface as a thrown JS error with the process AND the
	// per-thread state still usable, never abort the host. Driven through the
	// test-only `__panic_probe` export (the `panic_probe` cargo feature, which
	// `npm run test:napi` builds; a published artifact has no probe, so this
	// test skips against one). The probe panics INSIDE the language stores' slot (and the doc
	// arena's, with `format`), so the calls after it also prove the take/park
	// recovery across the real boundary.
	//
	// The thrown error is an `Error` whose message is exactly `panic: <payload>`, the C
	// FFI's text, which the corpus tools' panic gate classifies (`is_tsv_crash`,
	// whose own suite reads the same literal), and whose one own key is napi-rs's `code`,
	// `'GenericFailure'`.
	it(
		'a panic surfaces as a thrown JS error and the addon stays usable',
		{ skip: addon.__panic_probe === undefined && 'panic_probe feature not built' },
		() => {
			const is_probe_panic = (message: string) => (e: unknown) => {
				assert.ok(e instanceof Error, 'an Error');
				assert.equal(e.constructor, Error, 'a plain Error, no subclass');
				assert.equal(e.message, message);
				assert.ok(is_tsv_crash(e), 'the panic gate classifies it');
				assert.deepEqual(Object.entries(e), [['code', 'GenericFailure']]);
				return true;
			};
			assert.throws(
				() => addon.__panic_probe!(),
				is_probe_panic(NAPI_PANIC_PROBE_MESSAGE),
				'panic must throw'
			);
			// Repeatable: a second panic must also throw, not abort.
			assert.throws(
				() => addon.__panic_probe!(),
				is_probe_panic(NAPI_PANIC_PROBE_MESSAGE),
				'second panic must throw'
			);
			// a payload that is no string, as the C FFI renders one
			assert.throws(
				() => addon.__panic_probe_any!(),
				is_probe_panic('panic: <unknown>'),
				'a non-string payload must throw'
			);
			// The process survived and the per-thread state recovered: parse (the
			// stores) and format (the stores + the doc arena) still produce correct output.
			assert.equal(
				parse_typescript('const x = 1;').type,
				'Program',
				'parse must work after a panic'
			);
			assert.equal(
				addon.format_typescript('const   x=1'),
				'const x = 1;\n',
				'format must work after a panic'
			);
		}
	);

	// Worker threads are the one host shape that exercises the addon's threading
	// contract, and it has two independent halves:
	//
	//   1. **Context-awareness.** A worker is a fresh JS context in the same
	//      process. A non-context-aware addon either refuses to load there or
	//      corrupts state shared across contexts, and nothing else in the suite
	//      loads the addon twice.
	//   2. **The per-thread state.** Every export runs over thread-local stores and
	//      the doc arena (`tsv_lang::doc::arena::with_doc_arena`), reused across calls. Single-threaded
	//      tests cannot distinguish "per thread" from "one global", so a change that
	//      made the stores or the doc arena shared would pass everything else and
	//      corrupt output only under concurrency — the failure mode a consumer hits
	//      in a worker pool and never in CI.
	//
	// Each worker formats and parses in a loop and reports the DISTINCT outputs it
	// observed; a torn or interleaved result shows up as a second distinct value,
	// which is why the assertion is on the distinct set rather than on a sample.
	it('loads and produces stable output across concurrent worker threads', async () => {
		const worker_count = 4;
		const iterations = 50;
		const workers = Array.from(
			{ length: worker_count },
			() =>
				new Worker(WORKER_SOURCE, {
					eval: true,
					workerData: { lib_path, iterations }
				})
		);
		const outcomes = await Promise.all(workers.map(await_worker_message));
		for (const [i, outcome] of outcomes.entries()) {
			assert.deepEqual(
				outcome.formatted,
				['const x = 1;\n'],
				`worker ${i} saw more than one format result`
			);
			assert.deepEqual(outcome.css, ['a {\n\tcolor: red;\n}\n'], `worker ${i} css result drifted`);
			assert.equal(outcome.parsed_types.length, 1, `worker ${i} parse result drifted`);
			assert.equal(outcome.errors, iterations, `worker ${i} lost the returned-failure path`);
		}
	});
});

/** What `WORKER_SOURCE` posts back: the DISTINCT results each worker observed. */
interface WorkerOutcome {
	formatted: string[];
	css: string[];
	/** each distinct tape of one source, its words joined */
	parsed_types: string[];
	errors: number;
}

/**
 * The worker body, as CommonJS source for `new Worker(..., { eval: true })`.
 *
 * Inline rather than a sibling file on purpose: a second file would need Node's
 * type stripping to reach it, and the point of the test is the addon's behavior in
 * a bare worker context, not the loader path that got the worker there.
 */
const WORKER_SOURCE = `
const { parentPort, workerData } = require('node:worker_threads');
const mod = { exports: {} };
process.dlopen(mod, workerData.lib_path);
const addon = mod.exports;
const formatted = new Set();
const css = new Set();
const parsed_types = new Set();
let errors = 0;
for (let i = 0; i < workerData.iterations; i++) {
	formatted.add(addon.format_typescript('const   x=1'));
	css.add(addon.format_css('a{color:red}'));
	parsed_types.add(Array.from(addon.parse_tape_typescript('const x = 1;')).join(','));
	// A failure on every iteration too: the error path leaves through the same
	// per-thread stores and doc arena, so state the error path fails to park would
	// surface as a corrupted result on the NEXT iteration rather than as a failure here.
	const failed = addon.format_typescript('const = ;');
	if (typeof failed === 'object' && failed !== null && failed.ok === false) errors++;
}
parentPort.postMessage({
	formatted: [...formatted],
	css: [...css],
	parsed_types: [...parsed_types],
	errors
});
`;

/**
 * Resolve with a worker's single posted message, rejecting on a worker error or a
 * non-zero exit. The `exit` arm is what turns an ABORT — the failure mode this
 * whole file exists to rule out — into a failed assertion instead of a hung test:
 * an aborting worker posts nothing, so a message-only wait would time out with no
 * attribution.
 */
function await_worker_message(worker: Worker): Promise<WorkerOutcome> {
	return new Promise<WorkerOutcome>((resolve, reject) => {
		worker.once('message', resolve);
		worker.once('error', reject);
		worker.once('exit', (code) => {
			if (code !== 0) reject(new Error(`worker exited with code ${code} before posting a result`));
		});
	});
}
