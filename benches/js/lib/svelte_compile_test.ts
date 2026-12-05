/**
 * Tests for the compile bench's pure half (`svelte_compile.ts`): the Svelte it compiles with,
 * the groups and their rows, and the intersection rule.
 */

import assert from 'node:assert';
import { join } from 'node:path';
import { test } from 'vitest';
import {
	BENCH_SVELTE_DIR,
	COMPILE_BASELINE_ROW,
	COMPILE_GROUPS,
	type CompileRowName,
	intersect_accepted,
	row_side
} from './svelte_compile.ts';

test('the bench compiles with its own pinned Svelte install', () => {
	assert.ok(BENCH_SVELTE_DIR.endsWith(join('benches', 'js', 'node_modules', 'svelte')));
});

test('every group is named <operation>/svelte and carries the baseline row first', () => {
	const names = new Set<string>();
	for (const group of COMPILE_GROUPS) {
		assert.strictEqual(group.name, `${group.operation}/svelte`);
		assert.strictEqual(group.rows[0], COMPILE_BASELINE_ROW);
		assert.ok(group.rows.includes('svelte+tsv'));
		assert.strictEqual(new Set(group.rows).size, group.rows.length);
		names.add(group.name);
	}
	assert.strictEqual(names.size, COMPILE_GROUPS.length);
});

test('compile groups pass options and the parse group passes none; tsv+locations is parse-only', () => {
	for (const group of COMPILE_GROUPS) {
		const is_parse = group.operation === 'compile-parse';
		assert.strictEqual(group.compile_options === null, is_parse);
		assert.strictEqual(group.rows.includes('tsv+locations'), is_parse);
	}
});

test("svelte is the stock side, the rest tsv's", () => {
	assert.strictEqual(row_side('svelte'), 'stock');
	assert.strictEqual(row_side('svelte+tsv'), 'tsv');
	assert.strictEqual(row_side('tsv+locations'), 'tsv');
});

test('the intersection keeps what no row failed, in corpus order, and names each failing row', () => {
	const failures = new Map<CompileRowName, Map<string, string>>([
		['svelte', new Map([['b', 'stock error']])],
		[
			'svelte+tsv',
			new Map([
				['b', 'swapped error'],
				['d', 'swapped only']
			])
		]
	]);
	const { kept, dropped } = intersect_accepted(['a', 'b', 'c', 'd'], failures);
	assert.deepStrictEqual(kept, ['a', 'c']);
	assert.deepStrictEqual(dropped, [
		{ path: 'b', errors: { svelte: 'stock error', 'svelte+tsv': 'swapped error' } },
		{ path: 'd', errors: { 'svelte+tsv': 'swapped only' } }
	]);
});

test('the intersection with no failures keeps every file', () => {
	const { kept, dropped } = intersect_accepted(
		['a', 'b'],
		new Map([
			['svelte', new Map()],
			['svelte+tsv', new Map()]
		])
	);
	assert.deepStrictEqual(kept, ['a', 'b']);
	assert.deepStrictEqual(dropped, []);
});
