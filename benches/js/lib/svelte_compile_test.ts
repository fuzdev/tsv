/**
 * Tests for the compile bench's pure half (`svelte_compile.ts`): where the two sides live,
 * the version guard, the groups and their rows, and the intersection rule.
 */

import assert from 'node:assert';
import { join } from 'node:path';
import { test } from 'vitest';
import {
	check_side_versions,
	COMPILE_BASELINE_ROW,
	COMPILE_GROUPS,
	type CompileRowName,
	intersect_accepted,
	missing_sides,
	row_side,
	svelte_tsv_paths
} from './svelte_compile.ts';

test('the sides resolve under the sibling svelte-tsv checkout', () => {
	const paths = svelte_tsv_paths('/dev/tsv/');
	assert.strictEqual(paths.checkout, '/dev/svelte-tsv');
	assert.strictEqual(paths.fork, '/dev/svelte-tsv/packages/svelte');
	assert.strictEqual(paths.stock, '/dev/svelte-tsv/tmp/stock/packages/svelte');
});

test('missing_sides names every absent file of each side, and nothing when all exist', () => {
	const paths = svelte_tsv_paths('/dev/tsv');
	assert.deepStrictEqual(
		missing_sides(paths, () => true),
		[]
	);
	const absent = missing_sides(paths, (p) => !p.startsWith(paths.stock));
	assert.deepStrictEqual(absent, [
		`stock: ${join(paths.stock, 'package.json')}`,
		`stock: ${join(paths.stock, 'src/compiler/index.js')}`,
		`stock: ${join(paths.stock, 'node_modules')}`
	]);
});

test('the version guard passes equal versions', () => {
	assert.strictEqual(
		check_side_versions(
			{ version: '5.57.2', package_dir: '/s' },
			{ version: '5.57.2', package_dir: '/f' }
		),
		null
	);
});

test('the version guard refuses different versions, naming both', () => {
	const error = check_side_versions(
		{ version: '5.57.0', package_dir: '/s' },
		{ version: '5.57.2', package_dir: '/f' }
	);
	assert.ok(error !== null);
	assert.ok(error.includes('5.57.0') && error.includes('5.57.2'));
});

test('the version guard refuses a side with no version, even when both lack one', () => {
	assert.ok(
		check_side_versions({ version: '', package_dir: '/s' }, { version: '', package_dir: '/f' }) !==
			null
	);
	assert.ok(
		check_side_versions(
			{ version: '5.57.2', package_dir: '/s' },
			{ version: '', package_dir: '/f' }
		) !== null
	);
});

test('every group is named <operation>/svelte and carries the baseline row first', () => {
	const names = new Set<string>();
	for (const group of COMPILE_GROUPS) {
		assert.strictEqual(group.name, `${group.operation}/svelte`);
		assert.strictEqual(group.rows[0], COMPILE_BASELINE_ROW);
		assert.ok(group.rows.includes('svelte-tsv'));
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

test('svelte is the stock side, the rest the fork', () => {
	assert.strictEqual(row_side('svelte'), 'stock');
	assert.strictEqual(row_side('svelte-tsv'), 'fork');
	assert.strictEqual(row_side('tsv+locations'), 'fork');
});

test('the intersection keeps what no row failed, in corpus order, and names each failing row', () => {
	const failures = new Map<CompileRowName, Map<string, string>>([
		['svelte', new Map([['b', 'stock error']])],
		[
			'svelte-tsv',
			new Map([
				['b', 'fork error'],
				['d', 'fork only']
			])
		]
	]);
	const { kept, dropped } = intersect_accepted(['a', 'b', 'c', 'd'], failures);
	assert.deepStrictEqual(kept, ['a', 'c']);
	assert.deepStrictEqual(dropped, [
		{ path: 'b', errors: { svelte: 'stock error', 'svelte-tsv': 'fork error' } },
		{ path: 'd', errors: { 'svelte-tsv': 'fork only' } }
	]);
});

test('the intersection with no failures keeps every file', () => {
	const { kept, dropped } = intersect_accepted(
		['a', 'b'],
		new Map([
			['svelte', new Map()],
			['svelte-tsv', new Map()]
		])
	);
	assert.deepStrictEqual(kept, ['a', 'b']);
	assert.deepStrictEqual(dropped, []);
});
