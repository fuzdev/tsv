/**
 * The decisions `scripts/publish_crates.ts` makes beyond the registry's own answers
 * (`crates_io.ts`): which crates publish in which order, what `cargo semver-checks` grades each
 * one against, and which stale packaging state to clear. The filesystem is reached only through
 * the handles a caller passes, so every decision here is unit-tested offline (`crates_test.ts`).
 *
 * @module
 */

import type { FsDir } from '@fuzdev/gro/fs.ts';
import { is_fs_error } from '@fuzdev/gro/fs_error.ts';

import type { PublishedVersions } from './crates_io.ts';
import type { Result } from './result.ts';
import { type BumpLevel, version_parse } from './version.ts';

/** Compare two `<major>.<minor>.<patch>` versions; null when either is not one. */
export const version_compare = (a: string, b: string): number | null => {
	const va = version_parse(a);
	const vb = version_parse(b);
	if (!va || !vb) return null;
	return va.major - vb.major || va.minor - vb.minor || va.patch - vb.patch;
};

/** A crate as `cargo metadata --no-deps` describes it, cut to what the order reads. */
export interface MetadataPackage {
	name: string;
	version: string;
	publish: Array<string> | null;
	dependencies: Array<{ name: string; kind: string | null; path?: string }>;
}

/**
 * The publishable crates in an order cargo can publish them: every crate after each crate it
 * depends on through a normal or build edge (dev edges ship nothing a consumer resolves).
 * Ties keep `names`' own order, so the answer is stable. An error names a crate that
 * metadata does not describe, or a cycle.
 */
export const crates_publish_order = (
	packages: ReadonlyArray<MetadataPackage>,
	names: ReadonlyArray<string>
): Result<{ order: Array<string> }> => {
	const set = new Set(names);
	const by_name = new Map(packages.map((p) => [p.name, p]));
	const deps = new Map<string, Set<string>>();
	for (const name of names) {
		const pkg = by_name.get(name);
		if (!pkg) return { ok: false, error: `${name} is not in cargo metadata` };
		deps.set(
			name,
			new Set(
				pkg.dependencies
					.filter((d) => d.kind !== 'dev' && set.has(d.name) && d.name !== name)
					.map((d) => d.name)
			)
		);
	}
	const order: Array<string> = [];
	const placed = new Set<string>();
	while (order.length < names.length) {
		const next = names.find((n) => !placed.has(n) && [...deps.get(n)!].every((d) => placed.has(d)));
		if (next === undefined) {
			const stuck = names.filter((n) => !placed.has(n));
			return { ok: false, error: `dependency cycle among ${stuck.join(', ')}` };
		}
		order.push(next);
		placed.add(next);
	}
	return { ok: true, order };
};

/**
 * The `--release-type` that grades the release one `bump` past `version` as cargo's semver
 * reads it. `cargo semver-checks` takes the flag literally — `minor` admits no breaking change
 * — and applies cargo's 0.x reading only when it derives the type from two version numbers.
 * Before 1.0 the left-most non-zero component is the breaking one, so a `minor` bump of `0.y.z`
 * is graded `major` and a `patch` bump `minor`; at `0.0.z` every bump is `major`. An unparsable
 * `version` keeps `bump` as given.
 */
export const semver_checks_release_type = (version: string, bump: BumpLevel): BumpLevel => {
	const v = version_parse(version);
	if (v === null || v.major > 0) return bump;
	if (v.minor === 0) return 'major';
	return bump === 'patch' ? 'minor' : 'major';
};

/** What `cargo semver-checks` grades one crate against, or why it cannot. */
export type SemverPlan =
	| { kind: 'skip'; reason: string }
	| { kind: 'check'; baseline: string; release_type: BumpLevel | null };

/**
 * The semver gate's plan for one crate at `version`. The baseline is a published release on
 * crates.io — there is no committed snapshot — so a crate with none is SKIPPED, with a reason
 * the caller must print, never graded as a pass.
 *
 * - Not yet released at `version` (the release case — the tag's version, after the bump): the
 *   baseline is the highest published release below it, and the release type is left to
 *   `cargo semver-checks` to derive from the two version numbers. A `bump` is not needed.
 * - Already released at `version` (a rehearsal between releases): there is no release to
 *   grade unless `bump` names the level the next one would take; the tree is then graded
 *   against `version` itself at that level, as `semver_checks_release_type` maps it.
 */
export const crates_semver_plan = (
	versions: PublishedVersions,
	version: string,
	bump: BumpLevel | null
): SemverPlan => {
	const releases = (versions ?? []).filter((v) => !v.yanked && version_parse(v.num) !== null);
	if (releases.length === 0) {
		return {
			kind: 'skip',
			reason:
				versions === null
					? 'not on crates.io yet, so no published baseline'
					: 'no unyanked release on crates.io, so no published baseline'
		};
	}
	if (releases.some((v) => v.num === version)) {
		if (bump === null) {
			return {
				kind: 'skip',
				reason: `v${version} is already on crates.io, so there is no release to grade (--bump <level> grades this tree as the next one)`
			};
		}
		return {
			kind: 'check',
			baseline: version,
			release_type: semver_checks_release_type(version, bump)
		};
	}
	const below = releases
		.map((v) => v.num)
		.filter((num) => (version_compare(num, version) ?? 0) < 0)
		.sort((a, b) => version_compare(b, a)!);
	if (below.length === 0) {
		return {
			kind: 'skip',
			reason: `every release on crates.io is above v${version}, so no baseline precedes it`
		};
	}
	return { kind: 'check', baseline: below[0]!, release_type: null };
};

/** The docs.rs settings that name a crate's public feature set (`docsrs_crates.ts`). */
export interface FeatureSet {
	features: ReadonlyArray<string>;
	all_features: boolean;
	no_default_features: boolean;
}

/**
 * `cargo semver-checks` arguments for one crate: its baseline, and its features stated
 * EXPLICITLY as the docs.rs feature set — the public surface a consumer reads, never the
 * tool's own heuristic (every feature but a few name patterns), so the graded surface cannot
 * drift from what docs.rs renders when a feature is added or renamed.
 */
export const semver_checks_args = (
	name: string,
	feature_set: FeatureSet,
	plan: Extract<SemverPlan, { kind: 'check' }>
): Array<string> => [
	'semver-checks',
	'--package',
	name,
	'--baseline-version',
	plan.baseline,
	...(feature_set.all_features
		? ['--all-features']
		: feature_set.no_default_features
			? ['--only-explicit-features']
			: ['--default-features']),
	...feature_set.features.flatMap((f) => ['--features', f]),
	...(plan.release_type === null ? [] : ['--release-type', plan.release_type])
];

/**
 * Whether `child` of the `parent` directory under `$CARGO_HOME/registry/src/` is a local
 * overlay's unpack of one of this release's crates. `cargo publish --workspace` packages each
 * crate, then unpacks the siblings' tarballs into such a directory (named `-<hash>`, the
 * overlay registry having no host name) to verify the dependents against them — and at an
 * unchanged version it REUSES an unpack left by an earlier run, so a fix made since is not
 * the source verified. Only these directories are cleared before a publish.
 */
export const is_overlay_unpack = (
	parent: string,
	child: string,
	names: ReadonlyArray<string>,
	version: string
): boolean => is_overlay_parent(parent) && names.some((n) => child === `${n}-${version}`);

/** Whether a directory under `$CARGO_HOME/registry/src/` is a local overlay's (`-<hash>`),
 * the only kind of parent the cleanup may touch. */
export const is_overlay_parent = (name: string): boolean => /^-[0-9a-f]{16}$/.test(name);

/** The `$CARGO_HOME/registry/src` directory the packaging cleanup lists and removes beneath,
 * by names relative to it. */
export type RegistrySrcDir = Pick<FsDir, 'list' | 'stat' | 'remove'>;

/**
 * The two places the packaging cleanup writes, as `scripts/roots/package_state.ts` grants
 * them. A missing entry throws `FsError` `not_found`, the one failure the cleanup tolerates;
 * anything else that throws (a refusal of a directory outside the grant included) is fatal to
 * the caller.
 */
export interface PackageStateDeps {
	/** Removes the target directory's `package/` and everything in it. */
	remove_package_dir: () => Promise<void>;
	/** `$CARGO_HOME/registry/src`, or `null` when nothing is there. */
	registry_src: RegistrySrcDir | null;
}

/**
 * Remove what an earlier packaging at this version left for cargo to reuse: the target
 * directory's `package/` (from `cargo metadata`'s `target_directory`, so `CARGO_TARGET_DIR`
 * and `build.target-dir` are honored), and this release's overlay unpacks under
 * `registry_src` (`is_overlay_unpack`). An overlay parent left empty by the removal goes too,
 * by a NON-recursive remove, so it can never take content with it. A symlinked parent is
 * skipped, never followed.
 * @param options - `package_dir` and `registry_src` are the paths the result names
 * @returns every path removed
 * @throws on any failure but an entry already gone
 */
export const clear_package_state = async (
	deps: PackageStateDeps,
	options: {
		package_dir: string;
		registry_src: string;
		names: ReadonlyArray<string>;
		version: string;
	}
): Promise<Array<string>> => {
	const removed: Array<string> = [];
	const remove = async (op: () => Promise<void>, path: string): Promise<void> => {
		try {
			await op();
			removed.push(path);
		} catch (error) {
			if (!is_fs_error(error, 'not_found')) throw error;
		}
	};
	await remove(deps.remove_package_dir, options.package_dir);
	const src = deps.registry_src;
	if (src === null) return removed;
	const list = async (dir?: string): Promise<Array<string> | null> => {
		const names: Array<string> = [];
		try {
			for await (const entry of src.list(dir)) names.push(entry.name);
		} catch (error) {
			if (is_fs_error(error, 'not_found')) return null;
			throw error;
		}
		return names;
	};
	for (const parent of (await list()) ?? []) {
		if (!is_overlay_parent(parent)) continue;
		// a symlinked parent leads outside the cargo home, which cargo never makes, so it is no
		// unpack of ours; one gone since the listing has nothing left to clear
		const info = await src.stat(parent, { follow: false });
		if (info === null || info.kind === 'symlink') continue;
		const children = (await list(parent)) ?? [];
		const stale = children.filter((child) =>
			is_overlay_unpack(parent, child, options.names, options.version)
		);
		if (stale.length === 0) continue;
		const parent_path = `${options.registry_src}/${parent}`;
		for (const child of stale) {
			await remove(
				() => src.remove(`${parent}/${child}`, { recursive: true }),
				`${parent_path}/${child}`
			);
		}
		if (((await list(parent)) ?? ['?']).length === 0) {
			await remove(() => src.remove(parent), parent_path);
		}
	}
	return removed;
};
