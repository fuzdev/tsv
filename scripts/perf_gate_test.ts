import { deepStrictEqual, ok, strictEqual, throws } from 'node:assert';
import { test } from 'vitest';

import { HarnessError } from './git_snapshot.ts';
import {
	DEFAULT_ITERATIONS,
	DEFAULT_ROUNDS,
	format_gate_table,
	GATE_LEGS,
	gate_readings,
	gate_rows,
	parse_perf_gate_args,
	PERF_GATE_REGRESSION_PCT
} from './perf_gate.ts';

const [PROFILE, JSON_WIRE, TAPE] = GATE_LEGS as [
	(typeof GATE_LEGS)[number],
	(typeof GATE_LEGS)[number],
	(typeof GATE_LEGS)[number]
];

test('the legs are the runbook instruments, each in sweep mode', () => {
	deepStrictEqual(
		GATE_LEGS.map((leg) => leg.args.join(' ')),
		['profile --sweep --json', 'json_profile --sweep --json', 'json_profile --sweep --tape --json']
	);
	strictEqual(PERF_GATE_REGRESSION_PCT, 1.5);
	strictEqual(DEFAULT_ROUNDS % 2, 0);
});

test('gate_readings reads profile and json_profile totals per language and phase', () => {
	const profile = JSON.stringify({
		langs: { ts: { parse_us: 10, format_us: 20, total_us: 30 }, css: { parse_us: 1, format_us: 2 } }
	});
	deepStrictEqual(
		[...gate_readings(PROFILE, profile)],
		[
			['profile ts parse', 10],
			['profile ts format', 20],
			['profile css parse', 1],
			['profile css format', 2]
		]
	);
	const wire = JSON.stringify({ languages: { svelte: { parse_us: 3, write_us: 4, files: 9 } } });
	deepStrictEqual(
		[...gate_readings(JSON_WIRE, wire)],
		[
			['json svelte parse', 3],
			['json svelte write', 4]
		]
	);
	deepStrictEqual(
		[...gate_readings(TAPE, wire).keys()],
		['tape svelte parse', 'tape svelte write']
	);
});

test('gate_readings refuses output it cannot grade', () => {
	throws(() => gate_readings(PROFILE, 'not json'), HarnessError);
	throws(() => gate_readings(PROFILE, '{"languages":{}}'), /has no "langs"/);
	throws(
		() => gate_readings(JSON_WIRE, '{"languages":{"ts":{"parse_us":1}}}'),
		/ts has no write_us/
	);
});

test('gate_rows takes each side median and flags a delta over the line', () => {
	const rows = gate_rows([
		new Map([
			['b', [100, 102, 101]],
			['a', [200, 200, 200]]
		]),
		new Map([
			['b', [101, 103, 102]],
			['a', [204, 203, 205]]
		])
	]);
	deepStrictEqual(
		rows.map((row) => [row.key, row.base_us, row.cand_us, row.regressed]),
		[
			['a', 200, 204, true],
			['b', 101, 102, false]
		]
	);
	ok(Math.abs(rows[0]!.delta_pct - 2) < 1e-9);
	ok(Math.abs(rows[1]!.base_spread_pct - 2) < 1e-9);
	strictEqual(rows[0]!.base_spread_pct, 0);
});

test('gate_rows refuses a row one side lacks', () => {
	throws(
		() =>
			gate_rows([
				new Map([['a', [1]]]),
				new Map([
					['a', [1]],
					['b', [1]]
				])
			]),
		/rows on one side only: b/
	);
});

test('format_gate_table prints milliseconds, the signed delta and the verdict', () => {
	const table = format_gate_table(
		gate_rows([
			new Map([['profile ts format', [1000, 1000]]]),
			new Map([['profile ts format', [1020, 1020]]])
		])
	);
	strictEqual(
		table.split('\n')[2],
		'| profile ts format | 1.00 ms | 1.02 ms | +2.00% | 0.0% / 0.0% | OVER 1.5% |'
	);
});

test('parse_perf_gate_args: the defaults, the candidate, and the refusals', () => {
	deepStrictEqual(parse_perf_gate_args(['v0.12.0'], '/corpus'), {
		base_ref: 'v0.12.0',
		cand_ref: 'HEAD',
		rounds: DEFAULT_ROUNDS,
		iterations: DEFAULT_ITERATIONS,
		corpus: '/corpus'
	});
	deepStrictEqual(
		parse_perf_gate_args(['a', 'b', '--rounds', '4', '--iterations', '3', '--corpus', '/c'], '/x'),
		{ base_ref: 'a', cand_ref: 'b', rounds: 4, iterations: 3, corpus: '/c' }
	);
	throws(() => parse_perf_gate_args([], '/c'), /Usage: npm run perf:gate/);
	throws(() => parse_perf_gate_args(['a', 'b', 'c'], '/c'), /Usage/);
	throws(() => parse_perf_gate_args(['a', '--rounds', '3'], '/c'), /--rounds must be even/);
	throws(() => parse_perf_gate_args(['a', '--iterations', '0'], '/c'), /positive integer/);
	throws(() => parse_perf_gate_args(['a', '--bogus'], '/c'), HarnessError);
});
