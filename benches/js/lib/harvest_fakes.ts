/**
 * In-process fakes the harvest suites share: `git` answering `rev-parse` from a table (and the
 * snapshot's `status`), and the
 * checkout's files as a map that records every write and directory made. Test support only,
 * imported by the `*_test.ts` suites beside each harvest.
 *
 * @module
 */

import { GATE_CHECKOUT_IDS } from './gate_counts.ts';
import type { StampGit, StampWrites } from './harvest_stamp.ts';

/** A `git` whose `-C <repo> rev-parse <rev>` answers `ids[repo]` (or `ids['<repo>:<tree>']`
 * for `HEAD:<tree>`), and fails for a repo the table doesn't hold, recording each argv. A
 * `status` answers `status` (`--porcelain -z` text), or fails when it is `null`. */
export const fake_stamp_git = (
	ids: Record<string, string>,
	status: string | null = ''
): StampGit & { calls: Array<ReadonlyArray<string>> } => {
	const calls: Array<ReadonlyArray<string>> = [];
	return {
		calls,
		out: async (args) => {
			calls.push(args);
			if (args.includes('status')) {
				return status === null
					? { kind: 'exited', code: 128, stdout: '' }
					: { kind: 'exited', code: 0, stdout: status };
			}
			const [, repo, , rev] = args;
			const key = rev === 'HEAD' ? repo! : `${repo}:${rev!.slice('HEAD:'.length)}`;
			const id = ids[key];
			return id === undefined
				? { kind: 'exited', code: 128, stdout: '' }
				: { kind: 'exited', code: 0, stdout: `${id}\n` };
		}
	};
};

/** The checkout's files as a map, every write and directory made recorded in order. */
export const fake_files = (
	files: Record<string, string> = {}
): StampWrites & { files: Map<string, string>; log: string[] } => {
	const map = new Map(Object.entries(files));
	const log: string[] = [];
	return {
		files: map,
		log,
		exists: async (path) => map.has(path) || [...map.keys()].some((k) => k.startsWith(`${path}/`)),
		read_text: async (path) => {
			const text = map.get(path);
			if (text === undefined) throw new Error(`not found: ${path}`);
			return text;
		},
		write: async (path, data) => {
			log.push(`write ${path}`);
			map.set(path, data);
		},
		mkdir: async (path) => {
			log.push(`mkdir ${path}`);
		}
	};
};

/** A 40-hex id made from `seed`, so a test's ids read apart. */
export const fake_id = (seed: string): string =>
	[...seed]
		.map((c) => c.charCodeAt(0).toString(16))
		.join('')
		.padEnd(40, '0')
		.slice(0, 40);

/** A full commit id at the one `GATE_CHECKOUT_IDS` records `checkout`'s pins were measured at. */
export const measured_id = (checkout: string): string =>
	GATE_CHECKOUT_IDS[checkout]!.hash.padEnd(40, '0');

/** What a pinned-count failure says after naming one checkout off its measured commit,
 * spelled out so a change to the wording fails the suites. */
export const SKEW_TAIL =
	', the commit the pin was measured at (GATE_CHECKOUT_IDS in lib/gate_counts.ts): move the ' +
	'checkout there and re-run before any re-pin. `npm run pins:audit:checkouts` says which way ' +
	'it moved; a deliberate pull re-pins and re-records the id together.';

/** `values` as `JSON.stringify(values, null, '\t')` spells a list of strings, written by hand so a
 * change to the harvests' serialization fails the suites. */
export const tab_json_strings = (values: ReadonlyArray<string>): string =>
	values.length === 0 ? '[]' : `[\n${values.map((v) => `\t"${v}"`).join(',\n')}\n]`;
