/**
 * `npm run perf:gate -- <base-ref> [<cand-ref>]` — the release's perf gate: `tsv_debug`'s
 * `profile` and `json_profile` (the JSON wire, then the tape) in sweep mode over the `../corpora`
 * collections, two refs' release builds, interleaved round by round, failing on any parse,
 * format or wire-write regression over `PERF_GATE_REGRESSION_PCT` in any language.
 *
 * Why these instruments and not `perf:ab`: `perf:ab` times no wire write, and its warm drivers
 * measure the libraries rather than the debug tool's sweep. Why `--sweep`: a repeat loop, each
 * file run back to back, reads every phase low (TypeScript parse by a fifth to a quarter), so
 * only a sweep, every file once a round, sets a pass over many files beside another.
 *
 * Each side is extracted from git and built as `branch:report` builds one
 * (`scripts/branch_report/side.ts`: `cargo build --locked --release -p tsv_debug` at idle
 * priority, in a cleared build environment, into the side's own target directory), sharing
 * `branch:report`'s cache, so a side either tool has built is reused. The candidate is a
 * commit, `HEAD` by default: the working tree's uncommitted changes are not measured.
 *
 * Each round runs every leg on both sides back to back, the first side swapped every round, so
 * an even `--rounds` puts each side first equally often. A row is the median of a side's rounds;
 * its delta is the candidate's median over the base's. The spread (max over min, per side) says
 * how far one reading can wander, and a delta inside it is weak evidence either way: a row over
 * the line on a wide spread wants a quieter machine or more rounds before it is explained.
 *
 * The rule (docs/tasks.md §`perf:gate`): a row over the line is explained or fixed before the
 * release. The usual explanation is the instruction count: `npm run perf:ab -- <base-ref>`
 * reads it per phase, and a rise that holds across rounds is the change's real cost, which a
 * walk of instruction counts over the commits between the refs attributes.
 *
 * Exit codes: 0 every row under the line; 1 a row over it; 2 a harness error (bad arguments, a
 * ref that is not a commit, a build or run failure, output that does not parse, a row one side
 * lacks). Linux only (`nice`, `ionice`). Not in `check`: it builds two release trees.
 *
 * @module
 */

import { parseArgs } from 'node:util';

import { exit_code_of, format_ending, HarnessError } from './git_snapshot.ts';
import { whole_output } from './branch_report/legs.ts';
import {
	CommandLog,
	evict_sides,
	prepare_side,
	type ReportHost,
	run_build,
	type Side
} from './branch_report/side.ts';
import { median } from './branch_report/timing.ts';

/** A row regresses when the candidate's median is slower than the base's by more than this. */
export const PERF_GATE_REGRESSION_PCT = 1.5;

/** The gate's iteration count; each is one sweep, and a language's time is its files' summed
 * per-file medians. */
export const DEFAULT_ITERATIONS = 10;

/** Even, so each side goes first equally often. */
export const DEFAULT_ROUNDS = 6;

/** One instrument: the `tsv_debug` command it runs, the JSON key holding its per-language
 * totals, and the phases graded from them. */
export interface GateLeg {
	name: string;
	args: ReadonlyArray<string>;
	languages_key: 'langs' | 'languages';
	phases: ReadonlyArray<string>;
}

export const GATE_LEGS: ReadonlyArray<GateLeg> = [
	{
		name: 'profile',
		args: ['profile', '--sweep', '--json'],
		languages_key: 'langs',
		phases: ['parse_us', 'format_us']
	},
	{
		name: 'json',
		args: ['json_profile', '--sweep', '--json'],
		languages_key: 'languages',
		phases: ['parse_us', 'write_us']
	},
	{
		name: 'tape',
		args: ['json_profile', '--sweep', '--tape', '--json'],
		languages_key: 'languages',
		phases: ['parse_us', 'write_us']
	}
];

/** A leg's readings from one run: `<leg> <language> <phase>` to microseconds.
 * @throws `HarnessError` - when the output is not the leg's JSON or lacks a phase */
export const gate_readings = (leg: GateLeg, stdout: string): Map<string, number> => {
	let parsed: unknown;
	try {
		parsed = JSON.parse(stdout);
	} catch {
		throw new HarnessError(`tsv_debug ${leg.args[0]} printed no JSON`);
	}
	const languages = (parsed as Record<string, unknown> | null)?.[leg.languages_key];
	if (typeof languages !== 'object' || languages === null) {
		throw new HarnessError(`tsv_debug ${leg.args[0]}'s JSON has no "${leg.languages_key}"`);
	}
	const readings = new Map<string, number>();
	for (const [language, totals] of Object.entries(languages)) {
		for (const phase of leg.phases) {
			const value = (totals as Record<string, unknown>)[phase];
			if (typeof value !== 'number' || !Number.isFinite(value)) {
				throw new HarnessError(`tsv_debug ${leg.args[0]}: ${language} has no ${phase}`);
			}
			readings.set(`${leg.name} ${language} ${phase.replace(/_us$/, '')}`, value);
		}
	}
	return readings;
};

/** One graded row: each side's median over its rounds, and their spreads, in percent. */
export interface GateRow {
	key: string;
	base_us: number;
	cand_us: number;
	delta_pct: number;
	base_spread_pct: number;
	cand_spread_pct: number;
	regressed: boolean;
}

/** Max over min, minus one, in percent. */
const spread_pct = (values: ReadonlyArray<number>): number =>
	(Math.max(...values) / Math.min(...values) - 1) * 100;

/**
 * Grade every row both sides read, in key order.
 * @param samples - each side's readings, every round's appended
 * @throws `HarnessError` - for a row one side lacks, which no delta can grade
 */
export const gate_rows = (
	samples: readonly [Map<string, Array<number>>, Map<string, Array<number>>]
): Array<GateRow> => {
	const [base, cand] = samples;
	const one_sided = [
		...[...base.keys()].filter((key) => !cand.has(key)),
		...[...cand.keys()].filter((key) => !base.has(key))
	];
	if (one_sided.length > 0) {
		throw new HarnessError(`rows on one side only: ${one_sided.join(', ')}`);
	}
	return [...base.keys()].sort().map((key) => {
		const base_values = base.get(key)!;
		const cand_values = cand.get(key)!;
		const base_us = median(base_values)!;
		const cand_us = median(cand_values)!;
		const delta_pct = (cand_us / base_us - 1) * 100;
		return {
			key,
			base_us,
			cand_us,
			delta_pct,
			base_spread_pct: spread_pct(base_values),
			cand_spread_pct: spread_pct(cand_values),
			regressed: delta_pct > PERF_GATE_REGRESSION_PCT
		};
	});
};

const signed = (pct: number): string => `${pct >= 0 ? '+' : ''}${pct.toFixed(2)}%`;

/** The rows as a Markdown table, milliseconds per side. */
export const format_gate_table = (rows: ReadonlyArray<GateRow>): string =>
	[
		'| row | base | cand | delta | spread (base / cand) | verdict |',
		'| --- | ---: | ---: | ---: | ---: | --- |',
		...rows.map(
			(row) =>
				`| ${row.key} | ${(row.base_us / 1000).toFixed(2)} ms | ${(row.cand_us / 1000).toFixed(2)} ms | ` +
				`${signed(row.delta_pct)} | ${row.base_spread_pct.toFixed(1)}% / ${row.cand_spread_pct.toFixed(1)}% | ` +
				`${row.regressed ? `OVER ${PERF_GATE_REGRESSION_PCT}%` : 'pass'} |`
		)
	].join('\n');

export interface PerfGateOptions {
	base_ref: string;
	cand_ref: string;
	rounds: number;
	iterations: number;
	corpus: string;
}

const USAGE =
	'Usage: npm run perf:gate -- <base-ref> [<cand-ref>] [--rounds N] [--iterations N] [--corpus DIR]';

/**
 * Read the command line.
 * @throws `HarnessError` - for a missing ref, an extra positional, or a bad count
 */
export const parse_perf_gate_args = (
	argv: ReadonlyArray<string>,
	default_corpus: string
): PerfGateOptions => {
	let parsed;
	try {
		parsed = parseArgs({
			args: [...argv],
			allowPositionals: true,
			options: {
				rounds: { type: 'string' },
				iterations: { type: 'string' },
				corpus: { type: 'string' }
			}
		});
	} catch (error) {
		throw new HarnessError(`${error instanceof Error ? error.message : String(error)}\n${USAGE}`);
	}
	const { values, positionals } = parsed;
	if (positionals.length < 1 || positionals.length > 2) throw new HarnessError(USAGE);
	const count = (name: string, value: string | undefined, fallback: number): number => {
		if (value === undefined) return fallback;
		const n = Number(value);
		if (!Number.isInteger(n) || n < 1) {
			throw new HarnessError(`--${name} must be a positive integer, not "${value}"`);
		}
		return n;
	};
	const rounds = count('rounds', values.rounds, DEFAULT_ROUNDS);
	if (rounds % 2 !== 0) {
		throw new HarnessError(`--rounds must be even, so each side goes first equally often`);
	}
	return {
		base_ref: positionals[0]!,
		cand_ref: positionals[1] ?? 'HEAD',
		rounds,
		iterations: count('iterations', values.iterations, DEFAULT_ITERATIONS),
		corpus: values.corpus ?? default_corpus
	};
};

/** What the gate reaches: `branch:report`'s host, and where it writes. */
export interface PerfGateDeps {
	host: ReportHost;
	/** The 1-minute load average, printed beside the verdict. */
	load_1m: () => number;
	print: (line: string) => void;
	print_error: (line: string) => void;
}

/**
 * Build both sides, run the rounds, print the table and the verdict.
 * @returns `0` every row under the line, `1` a row over it
 * @throws `HarnessError` - for any harness failure, which the root reports as exit 2
 */
export async function run_perf_gate(deps: PerfGateDeps, options: PerfGateOptions): Promise<number> {
	const { host, print, print_error } = deps;
	const sides = [
		await prepare_side(host, options.base_ref, 'base'),
		await prepare_side(host, options.cand_ref, 'cand')
	] as const;
	await evict_sides(host.cache.dir, sides);
	const log = new CommandLog();
	for (const side of sides) {
		await run_build(
			host,
			side,
			['cargo', 'build', '--locked', '--release', '-p', 'tsv_debug'],
			log
		);
	}
	const binaries = sides.map((side: Side) =>
		host.cache.side_program(`${side.name}/target/release/tsv_debug`)
	);

	const samples: [Map<string, Array<number>>, Map<string, Array<number>>] = [new Map(), new Map()];
	const load_before = deps.load_1m();
	for (let round = 0; round < options.rounds; round++) {
		const order = round % 2 === 0 ? ([0, 1] as const) : ([1, 0] as const);
		print_error(`perf:gate: round ${round + 1} of ${options.rounds}`);
		for (const leg of GATE_LEGS) {
			for (const i of order) {
				const args = [...leg.args, '--iterations', String(options.iterations), options.corpus];
				const output = whole_output(
					await binaries[i]!.out(args, { cwd: host.checkout }),
					`tsv_debug ${leg.args[0]}`
				);
				if (exit_code_of(output) !== 0) {
					throw new HarnessError(
						`${sides[i]!.slot} tsv_debug ${args.join(' ')} ${format_ending(output)}: ${output.stderr}`
					);
				}
				for (const [key, value] of gate_readings(leg, output.stdout)) {
					const slot = samples[i].get(key);
					if (slot === undefined) samples[i].set(key, [value]);
					else slot.push(value);
				}
			}
		}
	}
	const rows = gate_rows(samples);
	const over = rows.filter((row) => row.regressed);

	print(
		`base: ${sides[0].ref} (${sides[0].commit.slice(0, 9)})\n` +
			`cand: ${sides[1].ref} (${sides[1].commit.slice(0, 9)})\n` +
			`corpus: ${options.corpus}\n` +
			`${options.rounds} interleaved rounds × --sweep --iterations ${options.iterations}; ` +
			`each row is a side's median over its rounds; 1-minute load ${load_before.toFixed(2)} ` +
			`before, ${deps.load_1m().toFixed(2)} after\n`
	);
	print(format_gate_table(rows));
	if (over.length === 0) {
		print(`\nperf:gate: PASS — every row within ${PERF_GATE_REGRESSION_PCT}%`);
		return 0;
	}
	print_error(
		`\nperf:gate: FAIL — ${over.map((row) => `${row.key} ${signed(row.delta_pct)}`).join(', ')}` +
			` over ${PERF_GATE_REGRESSION_PCT}%: explain each (\`npm run perf:ab -- ${options.base_ref}\` ` +
			'reads its instructions) or fix it before the release'
	);
	return 1;
}
