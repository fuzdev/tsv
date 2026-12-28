/**
 * The real-code snapshot every `benched` / `gated` corpus entry reads:
 * where the `fuzdev/corpora` checkout sits, which tree inside it consumers walk, and
 * the shape of its recipe (`manifest.json`, read by `corpora_manifest.ts`) — the recipe is
 * also where a collection's subpaths are spelled, so the corpus entries are derived from it
 * rather than restated. One spelling of the path, so the loader, the report's source links,
 * the styles harvest and its stamp, the checkout pin and the doctor cannot name the snapshot
 * three different ways.
 *
 * Imports nothing, so `scripts/` and the node-modules-free bench core can import it, and a
 * gro-hosted script links it with no host module.
 */

/** The sibling checkout — also the key `GATE_CHECKOUT_IDS` pins it under. */
export const CORPORA_ROOT = '../corpora';

/** The snapshot repo's canonical URL — what a missing-checkout remedy tells the reader to clone. */
export const CORPORA_URL = 'https://github.com/fuzdev/corpora';

/**
 * The subtree that IS the corpus, repo-relative — what the pin and the styles stamp
 * hash (`git rev-parse HEAD:collections`), so a tooling or doc commit in the snapshot
 * repo moves neither.
 */
export const CORPORA_TREE = 'collections';

/**
 * The one tree consumers walk. A corpus entry names a collection's upstream-relative
 * subpath beneath it (`collections/kit/packages/kit/src`), never the repo root, so the
 * walk sees only corpus files — the snapshot's own scaffolding lives outside it.
 */
export const CORPORA_COLLECTIONS = `${CORPORA_ROOT}/${CORPORA_TREE}`;

/**
 * How to put a changed snapshot back as its commit has it, for a message to end a sentence with.
 * Every command names the snapshot alone: the checkout around it holds its own ignored files. The
 * restore takes staged changes too, and nothing here says to delete what is left.
 */
export const CORPORA_RESTORE =
	'look first, since restoring throws away every edit there ' +
	`(git -C ${CORPORA_ROOT} status --ignored -- ${CORPORA_TREE}), then restore ` +
	`(git -C ${CORPORA_ROOT} restore --source=HEAD --staged --worktree -- ${CORPORA_TREE}) ` +
	'and review what that status still lists, files no commit holds';

/** The snapshot's recipe — one entry per collection, naming the upstream + the commit it vendored. */
export const CORPORA_MANIFEST = `${CORPORA_ROOT}/manifest.json`;

/** The manifest format this reader understands; a bump upstream is a change here. */
export const CORPORA_MANIFEST_VERSION = 2;

/** Whether a corpus entry path reads a snapshot collection. */
export function is_collection_path(path: string): boolean {
	return path.startsWith(`${CORPORA_COLLECTIONS}/`);
}

/**
 * A collection path split into the collection's name and its upstream-relative
 * subpath: `../corpora/collections/kit/packages/kit/src` → `kit` + `packages/kit/src`.
 * `null` for a path outside the snapshot.
 */
export function split_collection_path(path: string): { name: string; subpath: string } | null {
	if (!is_collection_path(path)) return null;
	const rest = path.slice(CORPORA_COLLECTIONS.length + 1);
	const slash = rest.indexOf('/');
	return slash === -1
		? { name: rest, subpath: '' }
		: { name: rest.slice(0, slash), subpath: rest.slice(slash + 1) };
}

/**
 * The line that lists the collections no bench or gate view reads, vendored ahead of their
 * triage, or `null` when there are none. It informs and never fails a run.
 */
export function unplaced_collections_line(names: readonly string[]): string | null {
	return names.length === 0
		? null
		: `${names.length} snapshot collection(s) not placed (whole-snapshot sweeps only): ${names.join(', ')}`;
}

/** One collection's provenance, extent and filter, as far as consumers here need them. */
export interface CorporaCollection {
	/** The upstream's canonical https GitHub URL. */
	url: string;
	/** The upstream commit the collection was vendored at (full SHA). */
	commit: string;
	/**
	 * The upstream-relative directories the snapshot vendors, in manifest order — what a
	 * consumer walks (`collections/<name>/<subpath>`), and what a live working tree of
	 * the same repo is diffed under. Spelled once, here, so a corpus entry never restates
	 * an upstream's layout (`corpus.ts` derives its entries from this list).
	 */
	subpaths: string[];
	/**
	 * Upstream-relative path prefixes the snapshot leaves out — the upstream's own test
	 * fixtures and vendored bundles. What a live working tree of the same repo must drop
	 * too before it can stand in for the collection (`live_diff_files`).
	 */
	exclude: string[];
	/**
	 * Who wrote the collection: `own` for the fuz ecosystem's authors, or `third_party`. What the `live` diff selects on.
	 */
	origin: CorporaOrigin;
}

/** A collection's `origin` in the manifest. */
export type CorporaOrigin = 'own' | 'third_party';

/**
 * The collections of manifest origin `own` among `collections` that are placed on the
 * bench — the ones the perf view must never hold, since it measures third-party code alone
 * and the author's own is the training input for profile-guided native builds. Empty
 * when the placement holds; `corpus.ts`'s catalog refuses to build otherwise.
 *
 * @param collections - each placed collection's name, whether the bench measures it, and
 *   its manifest origin
 * @returns the offending names, in the order given
 */
export function benched_own_collections(
	collections: Iterable<{ name: string; benched: boolean; origin: CorporaOrigin }>
): string[] {
	const names: string[] = [];
	for (const c of collections) if (c.benched && c.origin === 'own') names.push(c.name);
	return names;
}

/** Whether `path` equals `prefix` or lies beneath it (both `/`-separated, relative). */
export function is_under(path: string, prefix: string): boolean {
	return path === prefix || path.startsWith(`${prefix}/`);
}
