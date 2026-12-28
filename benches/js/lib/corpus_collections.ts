/**
 * Which collections of the `../corpora` snapshot the bench and gate views read — the one
 * table a collection is placed in. `corpus.ts` derives the views' entries from it.
 *
 * Imports nothing, so a gro-hosted script can ask whether a collection is placed without
 * loading the corpus loader's `node:*` modules.
 *
 * @module
 */

/**
 * How one placed collection reaches the views: `perf: true` benches it, `false` gates it
 * without benching it. Whole collections only — a bench-only slice is narrowed in the
 * snapshot's manifest, not here.
 */
export interface CollectionPlacement {
	perf: boolean;
}

/**
 * Every snapshot collection a bench or gate view reads, by collection name — the ONE
 * table that places a collection, and the only thing it says is whether the bench
 * measures it: placed means gated (`gates`) and swept (`robustness`), and `perf` opts
 * the collection onto the bench as well (`TIERS_BY_VIEW`). Who wrote a collection, and
 * which formatter shaped it, are not spelled here — the manifest's `origin` and
 * `shaped_by` say them — but the origin bounds the answer: the
 * bench measures third-party code alone, so an `own` collection placed `perf: true` is a
 * refusal (`build_catalog`). The entries themselves are DERIVED
 * from the snapshot's manifest (`corpus_entries`): one per `subpath` the manifest names
 * for the collection, so an upstream's layout is spelled once, in the snapshot's own
 * recipe (language-tools alone has six subpaths), and a collection whose layout moves
 * upstream re-spells nothing here.
 *
 * The table need not name every collection the manifest vendors: one vendored ahead of
 * its triage stays out of the views and is read only by the consumers that pin no count
 * (`corpus_snapshot_dir`); `corpus_unplaced_collections` names such collections for the
 * doctor and the corpus gates. The reverse — a name here the manifest no longer vendors —
 * is a refusal, since a view that quietly lost a collection would grade less than its pins
 * claim.
 *
 * Placing a collection adds rows to every corpus pins file and moves no other's; benching it
 * also moves the throughput headline and the styles harvest. Order matters: entries follow this
 * table, and the perf view's entry list is part of the styles harvest's stamp.
 */
export const COLLECTIONS: Record<string, CollectionPlacement> = {
	// The author's own code (manifest `origin: own`) — gated and swept, NOT benched: it is
	// reserved as the training input for profile-guided native builds, and a throughput
	// number measured over a binary's own training input would grade the training rather
	// than the engine.
	// Large apps
	zzz: { perf: false },
	// Fuz ecosystem
	fuz_app: { perf: false },
	fuz_blog: { perf: false },
	fuz_code: { perf: false },
	fuz_css: { perf: false },
	'docs.fuz.dev': { perf: false },
	fuz_repos: { perf: false },
	fuz_template: { perf: false },
	fuz_ui: { perf: false },
	fuz_util: { perf: false },
	mdz: { perf: false },
	// Build tooling
	gro: { perf: false },
	'svelte-docinfo': { perf: false },
	'tsv.fuz.dev': { perf: false },
	// Personal sites (public repos beyond the fuz ecosystem)
	'ryanatkn.com': { perf: false },
	// Personal apps
	earbetter: { perf: false },
	cosmicplayground: { perf: false },
	// Everything below is third-party (`origin: third_party`), the only code the bench may
	// measure: `perf: true` is the bench's corpus, and `perf: false` is gated only, for the
	// reason above its line.
	// Upstream framework source — each subpath a reviewed package `src/` tree, never a
	// whole monorepo, so build output and scaffolding stay out
	kit: { perf: true },
	svelte: { perf: true },
	'svelte.dev': { perf: true },
	// Svelte libraries and tooling, and the CSS libraries daisyui and open-props
	'flowbite-svelte': { perf: true },
	layerchart: { perf: true },
	layercake: { perf: true },
	'svelte-ux': { perf: true },
	'svelte-maplibre': { perf: true },
	'language-tools': { perf: true },
	'bits-ui': { perf: true },
	'shadcn-svelte': { perf: true },
	skeleton: { perf: true },
	xyflow: { perf: true },
	threlte: { perf: true },
	runed: { perf: true },
	// Not benched: it holds more bytes of Svelte than all the benched collections together, so
	// the Svelte rows would mostly time this one library
	'carbon-components-svelte': { perf: false },
	daisyui: { perf: true },
	'open-props': { perf: true },
	// Neutral TypeScript the formatter benchmarks elsewhere compare on
	'typescript-parser': { perf: true },
	storybook: { perf: true },
	continue: { perf: true }
};

/** Whether `COLLECTIONS` places the collection `name`, so that a gate view reads it. */
export function is_placed_collection(name: string): boolean {
	return Object.hasOwn(COLLECTIONS, name);
}
