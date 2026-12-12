/**
 * The reader for the real-code snapshot's recipe (`CORPORA_MANIFEST`, `corpora.ts`): its
 * collections by name, read once. Apart from `corpora.ts` so the snapshot's paths link
 * without `node:fs`.
 *
 * Node builtins only, so the node-modules-free bench core can import it.
 *
 * @module
 */

import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';

import { CORPORA_MANIFEST, CORPORA_MANIFEST_VERSION, type CorporaCollection } from './corpora.ts';

/** The manifest's shape, as far as this reader needs it — raw JSON, checked field by field. */
interface CorporaManifest {
	version: unknown;
	collections: unknown;
}

/**
 * The fields this reader takes from one manifest collection, or `null` when any is
 * missing or mistyped. Checked rather than trusted: the manifest is another repo's
 * file, and a shape change there that forgot the version bump must read as a loud
 * refusal here — not as `undefined` upstream links and an empty `exclude` that lets
 * the upstream's fixtures into the live diff.
 */
function read_collection(raw: unknown): ({ name: string } & CorporaCollection) | null {
	if (typeof raw !== 'object' || raw === null) return null;
	const { name, url, commit, subpaths, exclude, origin } = raw as Record<string, unknown>;
	if (typeof name !== 'string' || typeof url !== 'string' || typeof commit !== 'string') {
		return null;
	}
	const is_string_list = (v: unknown): v is string[] =>
		Array.isArray(v) && v.every((e) => typeof e === 'string');
	// A collection with no subpath vendors nothing a consumer could walk.
	if (!is_string_list(subpaths) || subpaths.length === 0) return null;
	const excludes = exclude === undefined ? [] : exclude;
	if (!is_string_list(excludes)) return null;
	if (origin !== 'own' && origin !== 'third_party') return null;
	return { name, url, commit, subpaths, exclude: excludes, origin };
}

/**
 * What reading the manifest found. `absent` is no file at all — the snapshot is not
 * checked out, which the corpus loader discloses in its own terms; `unreadable` is a
 * file this reader can't take (a version it doesn't know, or a collection missing a
 * field it needs) — drift, not absence, warned once here and refused by every consumer
 * that would derive a corpus from it.
 */
export type CorporaManifestRead =
	| { status: 'ok'; collections: Map<string, CorporaCollection> }
	| { status: 'absent' }
	| { status: 'unreadable'; reason: string };

let manifest_promise: Promise<CorporaManifestRead> | undefined;

/** The snapshot's collections by name, read once — see `CorporaManifestRead` for the two ways there are none. */
export function load_corpora_manifest(): Promise<CorporaManifestRead> {
	manifest_promise ??= (async (): Promise<CorporaManifestRead> => {
		let text: string;
		try {
			text = await readFile(resolve(CORPORA_MANIFEST), 'utf8');
		} catch {
			return { status: 'absent' };
		}
		const unreadable = (reason: string): CorporaManifestRead => {
			console.warn(
				`  ⚠ ${CORPORA_MANIFEST} ${reason} — no corpus entry can be derived from it, and ` +
					'sources link to the snapshot repo rather than their upstreams'
			);
			return { status: 'unreadable', reason };
		};
		let json: unknown;
		try {
			json = JSON.parse(text);
		} catch (e) {
			return unreadable(`is not JSON (${e})`);
		}
		// `JSON.parse` accepts `null` and scalars too; those must read as unreadable
		// rather than throw out of the field checks below.
		if (typeof json !== 'object' || json === null) return unreadable('is not a JSON object');
		const parsed = json as CorporaManifest;
		if (parsed.version !== CORPORA_MANIFEST_VERSION) {
			return unreadable(
				`is version ${parsed.version}; this reader knows ${CORPORA_MANIFEST_VERSION}`
			);
		}
		if (!Array.isArray(parsed.collections)) return unreadable('has no `collections` array');
		const collections = new Map<string, CorporaCollection>();
		for (const raw of parsed.collections) {
			const c = read_collection(raw);
			if (c === null) {
				return unreadable(
					`has a collection this reader can't read (${JSON.stringify(raw).slice(0, 80)}): ` +
						'its shape moved without a version bump'
				);
			}
			const { name, ...collection } = c;
			collections.set(name, collection);
		}
		return { status: 'ok', collections };
	})();
	return manifest_promise;
}
