import { deepStrictEqual, rejects, strictEqual } from 'node:assert';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, test } from 'vitest';

import { load_reject_set, REJECT_SETS, type RejectSet, STRICT_PREFIX } from './reject_sets.ts';

let dir: string;
beforeEach(() => {
	dir = mkdtempSync(join(tmpdir(), 'reject_sets_test-'));
});
afterEach(() => {
	rmSync(dir, { recursive: true, force: true });
});

const set_at = (source: string): RejectSet => ({
	source,
	pin: 0,
	task: 'bench:harvest:test',
	early_errors: false,
	judge: null
});

test('a strict-prefix entry is read behind the prefix, sorted by path, goal kept', async () => {
	writeFileSync(join(dir, 'b.js'), 'with (x) {}');
	writeFileSync(join(dir, 'a.js'), 'let let = 1;');
	writeFileSync(join(dir, 'c.ts'), 'class {}');
	const list = join(dir, 'list.json');
	writeFileSync(
		list,
		JSON.stringify([
			{ path: join(dir, 'b.js'), goal: 'script', strict_prefix: true },
			{ path: join(dir, 'a.js'), goal: 'module', strict_prefix: false },
			join(dir, 'c.ts')
		])
	);
	const files = await load_reject_set(set_at(list));
	deepStrictEqual(
		files?.map((f) => [f.path, f.content, f.goal, f.source]),
		[
			[join(dir, 'a.js'), 'let let = 1;', 'module', list],
			[join(dir, 'b.js'), STRICT_PREFIX + 'with (x) {}', 'script', list],
			[join(dir, 'c.ts'), 'class {}', undefined, list]
		]
	);
	strictEqual(files?.[1].bytes, Buffer.byteLength(STRICT_PREFIX + 'with (x) {}'));
});

test('a JavaScript entry is marked for the parsers with a JS mode, a TypeScript one is not', async () => {
	for (const name of ['a.js', 'b.mjs', 'c.ts', 'd.mts']) writeFileSync(join(dir, name), 'x');
	const list = join(dir, 'list.json');
	const names = ['a.js', 'b.mjs', 'c.ts', 'd.mts'];
	writeFileSync(list, JSON.stringify(names.map((name) => join(dir, name))));
	const files = await load_reject_set(set_at(list));
	deepStrictEqual(
		files?.map((f) => f.js),
		[true, true, undefined, undefined]
	);
});

test('an absent list reads as null, not an empty set', async () => {
	strictEqual(await load_reject_set(set_at(join(dir, 'absent.json'))), null);
});

test('a non-TypeScript-family entry is refused', async () => {
	writeFileSync(join(dir, 'x.css'), 'a {');
	const list = join(dir, 'list.json');
	writeFileSync(list, JSON.stringify([join(dir, 'x.css')]));
	await rejects(load_reject_set(set_at(list)), /not a TypeScript-family file/);
});

test('every set is pinned, and only a judged set names its judge', () => {
	for (const set of REJECT_SETS) {
		strictEqual(set.pin > 0, true, set.source);
		strictEqual(set.source.startsWith('benches/js/.cache/'), true, set.source);
	}
	deepStrictEqual(
		REJECT_SETS.map((s) => s.judge),
		[null, 'tsc']
	);
});
