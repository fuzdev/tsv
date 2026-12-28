/**
 * Tests that `strip:corpus`, `imports:corpus`, `tape:corpus` and `compile:via-tsv` ask about the
 * `../corpora` snapshot before anything else: one with uncommitted changes is refused with no program opened.
 * `corpora_snapshot_test.ts` has which snapshots are refused, and the two `corpus:compare` suites
 * their own gates' refusal.
 *
 * The first three load by URL: the strip and imports libraries name oracle packages that only the
 * bench install has, which this suite's typecheck does without.
 *
 * @module
 */

import { ok, strictEqual } from 'node:assert';
import { afterEach, test, vi } from 'vitest';

import { run_compile_via_tsv } from './compile_via_tsv.ts';
import { fake_stamp_git } from './lib/harvest_fakes.ts';

afterEach(() => {
	vi.restoreAllMocks();
});

/** Every reach of the gates; one the check should come before throws. */
const unreached = (): never => {
	throw new Error('reached past the snapshot check');
};
const refusal_deps = (status: string | null) => ({
	open_tsv_debug: unreached,
	write_hot_list: unreached,
	pins: { read: unreached, write: unreached },
	git: fake_stamp_git({}, status)
});
type Gate = (deps: ReturnType<typeof refusal_deps>, args?: readonly string[]) => Promise<number>;

const load_gate = async (name: string): Promise<Gate> => {
	const module = (await import(new URL(`./${name}.ts`, import.meta.url).href)) as Record<
		string,
		Gate
	>;
	return module[`run_${name}`]!;
};

const run = async (
	name: string,
	status: string | null,
	args: readonly string[] = []
): Promise<string[]> => {
	const lines: string[] = [];
	vi.spyOn(console, 'error').mockImplementation((...a: unknown[]) => void lines.push(a.join(' ')));
	strictEqual(await (await load_gate(name))(refusal_deps(status), args), 1);
	return lines;
};

const GATES = ['strip_corpus', 'imports_corpus', 'tape_corpus'];

test.each(GATES)('%s refuses a modified snapshot before it opens a program', async (name) => {
	const lines = await run(name, ' M collections/kit/a.ts\0');
	strictEqual(lines.length, 1);
	ok(lines[0]!.includes('uncommitted changes, in kit'), lines[0]);
});

test.each([
	['strip_corpus', '--update'],
	['imports_corpus', '--update'],
	['tape_corpus', '--update-hot']
])("%s %s refuses a snapshot git can't read", async (name, update) => {
	const lines = await run(name, null, [update]);
	strictEqual(lines.length, 1);
	ok(lines[0]!.startsWith("✗ git can't read ../corpora, "), lines[0]);
});

test('compile:via-tsv refuses a modified snapshot over the default corpus alone', async () => {
	const lines: string[] = [];
	vi.spyOn(console, 'error').mockImplementation((...a: unknown[]) => void lines.push(a.join(' ')));
	const run_over = (paths: string[], git: ReturnType<typeof fake_stamp_git>): Promise<number> =>
		run_compile_via_tsv({ open_tsv_debug: unreached, git }, { paths, verbose: false });
	strictEqual(await run_over([], fake_stamp_git({}, ' M collections/kit/a.ts\0')), 1);
	strictEqual(lines.length, 1);
	ok(lines[0]!.includes('uncommitted changes, in kit'), lines[0]);
	// a narrowed run reads the paths it is given, so it asks nothing of the snapshot
	const git = fake_stamp_git({}, ' M collections/kit/a.ts\0');
	ok((await run_over(['no/such/path'], git)) !== 0);
	strictEqual(git.calls.length, 0);
});
