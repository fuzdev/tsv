/**
 * Tests that a JS file reaches tsv as JS through the seams the bench and the corpus gates share:
 * tsv's published calls over an engine (`TsvBinding`), the parse rows of the conformance surface,
 * the tape gate's request, and the parse `imports:corpus` asks of oxc. Each reads a source both
 * languages take, so a dropped dialect changes no run's exit code. The two `corpus:compare`
 * suites, `skip_triage_test.ts` and `engine_parity_test.ts` hold their own tools' calls.
 *
 * The row registry and the imports library load by URL: they name packages that only the bench
 * install has, which this suite's typecheck does without.
 *
 * @module
 */

import { deepStrictEqual, throws } from 'node:assert';
import { test, vi } from 'vitest';

import { TsvRejection } from './lib/divergence/panic_errors.ts';
import { TsvBinding, type TsvEngine } from './lib/tsv_api.ts';
import type { Dialect, Language, ParseGoal } from './lib/types.ts';
import { tape_request } from './tape_corpus.ts';

// `tsv-internal` is a row of one runtime alone, and its call is graded here too
vi.mock('./lib/runtime.ts', async (original) => ({
	...(await original<typeof import('./lib/runtime.ts')>()),
	row_runs_on: () => true
}));

// deno-lint-ignore no-explicit-any
const load = (path: string): Promise<any> => import(new URL(path, import.meta.url).href);

/** A binding over an engine that records what each raw export is handed, and refuses it. */
class RecordingBinding extends TsvBinding {
	readonly name = 'recording';
	calls: Array<[string, string | undefined, string | undefined]> = [];
	constructor() {
		super();
		const recording = (operation: string) => {
			const call = (_source: string, source_type?: string, dialect?: string) => {
				this.calls.push([operation, source_type, dialect]);
				return {
					ok: false as const,
					error: {
						kind: 'parse',
						message: 'x',
						frame: '> 1 | x',
						start: 0,
						end: 1,
						loc: { start: { line: 1, column: 0 }, end: { line: 1, column: 1 } }
					}
				};
			};
			return { svelte: call, typescript: call, css: call };
		};
		this.bind({
			parse_tape: recording('parse'),
			format: recording('format'),
			parse_internal: recording('parse_internal')
		} satisfies TsvEngine);
	}
	async init(): Promise<void> {}
}

test("tsv's published calls hand the engine the dialect, beside the goal", () => {
	const binding = new RecordingBinding();
	const refused = (call: () => unknown): void => throws(call, TsvRejection);
	refused(() => binding.parse('x', 'typescript', undefined, 'js'));
	refused(() => binding.parse('x', 'typescript', 'script', 'js'));
	refused(() => binding.parse('x', 'typescript', 'script'));
	refused(() => binding.format('x', 'typescript', 'js'));
	refused(() => binding.format('x', 'typescript'));
	refused(() => binding.parse_internal('x', 'typescript', 'script', 'js'));
	// the two languages that refuse one are handed none
	refused(() => binding.parse('x', 'svelte', undefined, 'js'));
	refused(() => binding.format('x', 'css', 'js'));
	refused(() => binding.parse_internal('x', 'css', undefined, 'js'));
	deepStrictEqual(binding.calls, [
		['parse', undefined, 'js'],
		['parse', 'script', 'js'],
		['parse', 'script', undefined],
		['format', undefined, 'js'],
		['format', undefined, undefined],
		['parse_internal', 'script', 'js'],
		['parse', undefined, undefined],
		['format', undefined, undefined],
		['parse_internal', undefined, undefined]
	]);
});

test("tsv's parse rows read a JS file as JS, and any other with no dialect named", async () => {
	const { get_benchmark_tasks } = await load('./lib/implementations.ts');
	const calls: Array<[string, ParseGoal | undefined, Dialect | undefined]> = [];
	const recording = (slot: string) => {
		const parse = (_source: string, _language: Language, goal?: ParseGoal, dialect?: Dialect) =>
			void calls.push([slot, goal, dialect]);
		return { parse, parse_internal: parse, has_parse_internal: true };
	};
	const impls = { canonical: {}, native: recording('native'), wasm: recording('wasm') };
	const rows = ['tsv', 'tsv-wasm', 'tsv-internal', 'tsv-wasm-internal'];
	const tasks = get_benchmark_tasks(impls, 'parse', 'typescript', {
		corpus_kind: 'conformance'
	}).filter((task: { name: string }) => rows.includes(task.name));
	deepStrictEqual(
		tasks.map((task: { name: string }) => task.name),
		rows
	);
	for (const task of tasks) {
		calls.length = 0;
		task.run('x', 'typescript', 'script', true);
		task.run('x', 'typescript', 'script');
		deepStrictEqual(
			calls.map(([, goal, dialect]) => [goal, dialect]),
			[
				['script', 'js'],
				['script', undefined]
			],
			task.name
		);
	}
});

test('the tape gate asks for a file in the dialect its path has', () => {
	const dialect_of = (path: string, language: Language) =>
		tape_request({ path, language, content: '' }).dialect;
	deepStrictEqual(
		[
			dialect_of('a.js', 'typescript'),
			dialect_of('a.ts', 'typescript'),
			dialect_of('a.svelte', 'svelte'),
			dialect_of('a.css', 'css')
		],
		['js', 'ts', undefined, undefined]
	);
});

test('oxc is asked for a JS file as JS, then under its TypeScript name where it refuses', async () => {
	const { oxc_script } = await load('./imports_corpus.ts');
	const asked = (path: string): Array<string> => {
		const names: Array<string> = [];
		const parseSync = (name: string) => {
			names.push(name);
			return { errors: [{ severity: 'Error', message: 'refused' }] };
		};
		oxc_script({ parseSync, note: () => {} }, path, '', 0, 'module');
		return names;
	};
	deepStrictEqual(asked('a.js'), ['a.js', 'a.ts']);
	deepStrictEqual(asked('a.mjs'), ['a.mjs', 'a.mts']);
	deepStrictEqual(asked('a.ts'), ['a.ts']);
});
