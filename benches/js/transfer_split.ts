/**
 * The transfer split — `npm run transfer:split`: a parse call from JS in two parts, for the three
 * TypeScript parsers whose trees reach JS as a binary buffer: tsv, yuku and oxc-parser's raw
 * transfer. The bench's rows time the whole call (docs/benchmarks.md); this times the part of
 * each call that ends before any object of the tree is built, and reads the object building
 * as the rest.
 *
 * Each tool's **full** arm is its bench row's own call, through the row's wrapper and pinned
 * options. Its **native** arm is the nearest call its package offers that hands over the buffer
 * and builds nothing:
 *
 * - tsv: `parse_tape_typescript` through the loader's reused buffer — the parse, the tape
 *   write, and the copy into the engine-owned buffer.
 * - yuku: `parse()` with `.program` never read — the parse and the buffer it writes.
 * - oxc-parser: lazy mode (`experimentalLazy`) with no node read, disposed at once — the source
 *   written into the shared buffer and the parse in place, plus making and disposing the lazy
 *   result, which the eager path the row times doesn't do.
 *
 * So the three native arms are not one tier, and none is a row (docs/benchmarks.md §Fairness
 * caveats): tsv's and yuku's include writing a buffer and oxc's has none to write, which is the
 * difference between the designs and the reason to print them side by side.
 * **objects** is full less native: building the tree, and whatever the two halves cost each
 * other when they share one loop.
 *
 * Over the `perf` view's TypeScript files that all three accept, every arm a sweep (each file
 * once), the arms' order rotating pass to pass, a collected heap before each sweep; the report
 * is each arm's median sweep. Parse and write can't be told apart for yuku or oxc-parser from
 * their packages, so this splits no further than the call.
 *
 * One machine, one sitting: read the shares, not the absolute times. Every arm shares one
 * process here, and an arm that builds objects moves with what else that process has allocated
 * (yuku's full arm most, by several percent between this and a run of its own), so the bench's
 * rows, each timed in a process of its own, stay the reference for the totals.
 *
 * Runs under Node (`benches/js/roots/transfer_split.ts`): its reach is the corpus, read through
 * the corpus loader, the profile-guided N-API addon and the harness's `node_modules`. It writes
 * nothing and gates nothing.
 *
 * @module
 */

import { CorpusLoader } from './lib/corpus.ts';
import { NapiImplementation } from './lib/napi.ts';
import { OxcRawImplementation } from './lib/oxc_raw.ts';
import { load_all_versions } from './lib/versions.ts';
import { YukuImplementation } from './lib/yuku.ts';

/** What `run_transfer_split` reaches beyond the corpus loader's reads and the loaded engines. */
export interface TransferSplitDeps {
	/** Collects garbage between sweeps, when the process exposes it. */
	gc?: () => void;
}

/** Timed passes per arm. */
const PASSES = 15;
/** Untimed passes over every arm first. */
const WARMUP_PASSES = 3;

const median = (values: number[]): number => {
	const sorted = [...values].sort((a, b) => a - b);
	return sorted[Math.floor(sorted.length / 2)]!;
};

/** One tool's two timed calls. */
interface Tool {
	name: string;
	version: string;
	/** The call that hands over the buffer and builds nothing. */
	native: (source: string) => unknown;
	/** The bench row's call: the whole tree. */
	full: (source: string) => unknown;
}

/**
 * The split, printing its report.
 * @returns the exit code: `1` when no file is accepted by all three, else `0`
 */
export async function run_transfer_split(deps: TransferSplitDeps): Promise<number> {
	const versions = await load_all_versions();
	const tsv = new NapiImplementation();
	const yuku = new YukuImplementation('yuku', versions.yuku);
	const oxc = new OxcRawImplementation(versions.oxc);
	await tsv.init();
	await yuku.init();
	await oxc.init();
	const tape = tsv.engine.parse_tape.typescript;
	const tools: Tool[] = [
		{
			name: 'tsv',
			version: 'this checkout',
			native: (source) => tape(source),
			full: (source) => tsv.parse(source, 'typescript')
		},
		{
			name: 'yuku',
			version: yuku.version,
			native: (source) => yuku.parse_unread(source),
			full: (source) => yuku.parse(source, 'typescript')
		},
		{
			name: 'oxc-parser raw transfer',
			version: versions.oxc['oxc-parser'],
			native: (source) => oxc.parse_lazy_unread(source),
			full: (source) => oxc.parse(source, 'typescript')
		}
	];

	const files = (await new CorpusLoader('perf').load(() => {})).filter(
		(file) => file.language === 'typescript'
	);
	// the files every tool accepts, by both of its calls, so every arm sweeps one list
	const sources: string[] = [];
	for (const file of files) {
		try {
			for (const tool of tools) {
				tool.native(file.content);
				tool.full(file.content);
			}
		} catch {
			continue;
		}
		sources.push(file.content);
	}
	if (sources.length === 0) {
		console.error('✗ no TypeScript file in the perf view is accepted by all three');
		return 1;
	}

	let sink: unknown;
	const arms: Array<{ tool: Tool; part: 'native' | 'full'; times: number[] }> = tools.flatMap(
		(tool) => [
			{ tool, part: 'native' as const, times: [] },
			{ tool, part: 'full' as const, times: [] }
		]
	);
	const sweep = (call: (source: string) => unknown): void => {
		for (const source of sources) sink = call(source);
	};
	for (let pass = 0; pass < WARMUP_PASSES; pass++) {
		for (const arm of arms) sweep(arm.tool[arm.part]);
	}
	for (let pass = 0; pass < PASSES; pass++) {
		const first = pass % arms.length;
		for (const arm of [...arms.slice(first), ...arms.slice(0, first)]) {
			deps.gc?.();
			const start = performance.now();
			sweep(arm.tool[arm.part]);
			arm.times.push(performance.now() - start);
		}
	}
	void sink;

	console.log(
		`transfer split: ${sources.length} of ${files.length} TypeScript files from the perf view, accepted by all three; ${PASSES} passes, median sweep${deps.gc ? '' : ' (no --expose-gc: the heap was not collected between sweeps)'}`
	);
	console.log('');
	console.log('| tool | version | native ms | objects ms | full ms | native share |');
	console.log('| --- | --- | --- | --- | --- | --- |');
	for (const tool of tools) {
		const ms = (part: 'native' | 'full'): number =>
			median(arms.find((arm) => arm.tool === tool && arm.part === part)!.times);
		const native = ms('native');
		const full = ms('full');
		console.log(
			`| ${tool.name} | ${tool.version} | ${native.toFixed(0)} | ${(full - native).toFixed(0)} | ${full.toFixed(0)} | ${((native / full) * 100).toFixed(0)}% |`
		);
	}
	console.log('');
	console.log(
		'native: the call up to the buffer, no object of the tree built — tsv parse + tape write + copy; yuku parse + buffer write; oxc-parser parse in the shared buffer + a lazy result made and disposed. objects: full less native.'
	);
	return 0;
}
