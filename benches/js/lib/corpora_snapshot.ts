/**
 * Whether the `../corpora` checkout is the snapshot its commit names: what `doctor` reports and
 * what a gate that compares counts asks before it grades. The gates read the working tree, so
 * bytes the commit doesn't hold would be counted under its name.
 *
 * `git` comes from the caller (`StampGit`), so the module imports no package.
 *
 * @module
 */

import { CORPORA_COLLECTIONS, CORPORA_RESTORE, CORPORA_ROOT, CORPORA_TREE } from './corpora.ts';
import { GATE_CHECKOUT_IDS } from './gate_counts.ts';
import { checkout_hash, short_commit, type StampGit } from './harvest_stamp.ts';

/** A `git status --porcelain -z` entry: its two status letters, a space, and the path as it is. */
const STATUS_ENTRY = /^([ MTADRCU?!]{2}) (.+)$/s;

/**
 * The collections holding a file the commit doesn't, or lacking one it does, each once in git's
 * order (a change beneath no collection, by its path), or `null` when git can't say. An untracked
 * file counts, and so does an ignored one: the gates walk the directory, whatever git ignores.
 * Empty means git listed nothing at all: output that doesn't read as an entry is named as it
 * stands, never dropped.
 *
 * It asks for the paths unquoted (`-z`) and says which files to list, so neither a path's
 * characters nor a user's `status.showUntrackedFiles` hides one, and it writes nothing to the
 * checkout: a plain `git status` would refresh its index.
 */
export async function modified_collections(git: StampGit): Promise<string[] | null> {
	let status: string;
	try {
		const out = await git.out([
			'--no-optional-locks',
			'-C',
			CORPORA_ROOT,
			'status',
			'--porcelain',
			'-z',
			'--untracked-files=normal',
			'--ignored',
			'--',
			CORPORA_TREE
		]);
		if (out.kind !== 'exited' || out.code !== 0) return null;
		status = out.stdout;
	} catch {
		return null;
	}
	if (status === '') return [];
	const names = new Set<string>();
	const add = (path: string): void => {
		const beneath = path.startsWith(`${CORPORA_TREE}/`) ? path.slice(CORPORA_TREE.length + 1) : '';
		names.add(beneath.split('/')[0] || path);
	};
	const fields = status.split('\0').filter((field) => field !== '');
	for (let i = 0; i < fields.length; i++) {
		const [, letters, path] = STATUS_ENTRY.exec(fields[i]!) ?? [];
		add(path ?? fields[i]!);
		// a rename or a copy is followed by the name it came from, a field of its own
		if (letters !== undefined && /[RC]/.test(letters) && i + 1 < fields.length) add(fields[++i]!);
	}
	if (names.size === 0) add(`${CORPORA_TREE}/`);
	return [...names];
}

/**
 * Whether a gate may compare its counts over the snapshot as it is on disk. A snapshot with
 * uncommitted changes may not, and the refusal is printed: its collections, and the ways out. One
 * at another tree than the pins' may, with a warning: a clean snapshot off the pin is how a re-pin
 * is measured. One git can't read may be graded, with a warning, and never written from.
 * @param options.update - whether the run writes what it reads or counts to a file later runs trust:
 *   a pins file, the hot-shape list, the harvest's stamped cache
 * @param options.log - prints each line, by default to stderr, which a `--json` report leaves free
 */
export async function check_corpora_snapshot(
	git: StampGit,
	{ update = false, log = console.error }: { update?: boolean; log?: (line: string) => void } = {}
): Promise<boolean> {
	const unread = (): boolean => {
		const unknown = `git can't read ${CORPORA_ROOT}, so whether ${CORPORA_TREE}/ is as committed is unknown: `;
		log(
			update
				? `✗ ${unknown}the counts may be of files no commit holds, so nothing was run or written`
				: `⚠ ${unknown}a count that moves may be the snapshot's`
		);
		return !update;
	};
	const modified = await modified_collections(git);
	if (modified === null) return unread();
	if (modified.length > 0) {
		log(
			`✗ ${CORPORA_COLLECTIONS} has uncommitted changes, in ${modified.join(', ')}: the counts would ` +
				'be of files no commit holds, so nothing was graded.\n' +
				`  To measure the changes, commit them there. To drop them, ${CORPORA_RESTORE}.`
		);
		return false;
	}
	const pin = GATE_CHECKOUT_IDS[CORPORA_ROOT]!.hash;
	const tree = await checkout_hash(git, { path: CORPORA_ROOT, tree: CORPORA_TREE });
	if (tree === null) return unread();
	if (!tree.startsWith(pin)) {
		log(
			`⚠ ${CORPORA_ROOT}:${CORPORA_TREE} is at ${short_commit(tree)}, not the ${pin} the pins were measured ` +
				"at: a count that moves may be the snapshot's. `npm run pins:audit:checkouts` names what moved"
		);
	}
	return true;
}
