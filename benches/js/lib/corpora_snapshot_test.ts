/**
 * Tests for `corpora_snapshot.ts` over a fake `git`: which collections a status names, and which
 * snapshots a counting gate refuses, warns about, and grades in silence. The statuses are
 * `--porcelain -z`'s: each entry ends in a NUL, and a rename's old name is an entry of its own.
 *
 * @module
 */

import { deepStrictEqual, ok, strictEqual } from 'node:assert';
import { test } from 'vitest';

import { CORPORA_RESTORE } from './corpora.ts';
import { check_corpora_snapshot, modified_collections } from './corpora_snapshot.ts';
import { GATE_CHECKOUT_IDS } from './gate_counts.ts';
import { fake_id, fake_stamp_git } from './harvest_fakes.ts';

const PIN = GATE_CHECKOUT_IDS['../corpora']!.hash;
const PINNED = { '../corpora:collections': PIN.padEnd(40, '0') };

/** Runs the check over `git`; whether the gate may grade, and what was printed. */
const check = async (
	git: Parameters<typeof check_corpora_snapshot>[0],
	update = false
): Promise<{ may_grade: boolean; lines: string[] }> => {
	const lines: string[] = [];
	const log = (line: string): void => void lines.push(line);
	return { may_grade: await check_corpora_snapshot(git, { update, log }), lines };
};

test('modified_collections names each collection a status holds once, a rename by both', async () => {
	const status =
		' M collections/kit/a.ts\0 M collections/kit/b.ts\0?? collections/zzz/café.ts\0' +
		'R  collections/mdz/a.ts\0collections/gro/src/collections/a.ts\0 D collections/loose.ts\0';
	const git = fake_stamp_git(PINNED, status);
	deepStrictEqual(await modified_collections(git), ['kit', 'zzz', 'mdz', 'gro', 'loose.ts']);
	deepStrictEqual(await modified_collections(fake_stamp_git(PINNED, '')), []);
	deepStrictEqual(await modified_collections(fake_stamp_git(PINNED, '?? collections/\0')), [
		'collections/'
	]);
});

test('modified_collections reads a path git would quote', async () => {
	for (const name of ['a"b.ts', 'a -> b.ts', 'a\nb.ts', 'a\\b.ts', ' a.ts']) {
		const git = fake_stamp_git(PINNED, `?? collections/kit/${name}\0`);
		deepStrictEqual(await modified_collections(git), ['kit'], name);
	}
});

test('modified_collections asks for unquoted paths, and for untracked and ignored files whatever the config', async () => {
	const git = fake_stamp_git(PINNED, '!! collections/kit/a.log\0');
	deepStrictEqual(await modified_collections(git), ['kit']);
	deepStrictEqual(git.calls, [
		[
			'--no-optional-locks',
			'-C',
			'../corpora',
			'status',
			'--porcelain',
			'-z',
			'--untracked-files=normal',
			'--ignored',
			'--',
			'collections'
		]
	]);
});

test('a status that names no collection is refused, never read as clean', async () => {
	for (const status of ['?? "collections/kit/a.ts"\n', 'warning', '\0', '\n']) {
		const git = fake_stamp_git(PINNED, status);
		ok((await modified_collections(git))!.length > 0, JSON.stringify(status));
		strictEqual((await check(git)).may_grade, false, JSON.stringify(status));
	}
});

test("modified_collections is null when git can't say", async () => {
	strictEqual(await modified_collections(fake_stamp_git(PINNED, null)), null);
	strictEqual(await modified_collections({ out: () => Promise.reject(new Error('no git')) }), null);
});

test('a modified snapshot is refused, naming its collections and the ways out', async () => {
	const { may_grade, lines } = await check(fake_stamp_git(PINNED, ' M collections/kit/a.ts\0'));
	strictEqual(may_grade, false);
	strictEqual(lines.length, 1);
	ok(lines[0]!.startsWith('✗ ../corpora/collections has uncommitted changes, in kit: '), lines[0]);
	ok(lines[0]!.includes('To measure the changes, commit them there.'), lines[0]);
	ok(lines[0]!.includes(CORPORA_RESTORE), lines[0]);
});

test('the way out reaches no path but the snapshot, looks before it restores, and says what is lost', async () => {
	const { lines } = await check(fake_stamp_git(PINNED, ' M collections/kit/a.ts\0'));
	const commands = lines[0]!.match(/git -C [^()]*/g)!;
	deepStrictEqual(commands, [
		'git -C ../corpora status --ignored -- collections',
		'git -C ../corpora restore --source=HEAD --staged --worktree -- collections'
	]);
	for (const command of commands) ok(command.endsWith(' -- collections'), command);
	ok(CORPORA_RESTORE.startsWith('look first, since restoring throws away every edit there'));
	ok(!/delete/.test(lines[0]!), lines[0]);
});

test('a clean snapshot at the pin is graded in silence, and one off it with a warning', async () => {
	deepStrictEqual(await check(fake_stamp_git(PINNED, '')), { may_grade: true, lines: [] });
	const moved = fake_id('moved');
	const { may_grade, lines } = await check(fake_stamp_git({ '../corpora:collections': moved }, ''));
	strictEqual(may_grade, true);
	strictEqual(lines.length, 1);
	ok(
		lines[0]!.startsWith(`⚠ ../corpora:collections is at ${moved.slice(0, 9)}, not the ${PIN} `),
		lines[0]
	);
});

test("a snapshot git can't read is graded with a warning, and never updated from", async () => {
	// its status unread, then its tree
	for (const git of [fake_stamp_git(PINNED, null), fake_stamp_git({}, '')]) {
		const graded = await check(git);
		strictEqual(graded.may_grade, true);
		strictEqual(graded.lines.length, 1);
		ok(graded.lines[0]!.startsWith("⚠ git can't read ../corpora, "), graded.lines[0]);
		const updated = await check(git, true);
		strictEqual(updated.may_grade, false);
		strictEqual(updated.lines.length, 1);
		ok(updated.lines[0]!.startsWith("✗ git can't read ../corpora, "), updated.lines[0]);
	}
});

test('a clean snapshot off the pin may be updated from: that is a re-pin', async () => {
	const git = fake_stamp_git({ '../corpora:collections': fake_id('moved') }, '');
	strictEqual((await check(git, true)).may_grade, true);
});
