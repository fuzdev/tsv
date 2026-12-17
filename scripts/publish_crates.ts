/**
 * The crates.io publish's dry run: what the release workflow's `crates` job runs before its
 * `publish_crates` job publishes (`scripts/publish_crates_ci.ts`). The crates publish only from
 * that workflow, by crates.io trusted publishing — each crate refuses a token — so nothing here
 * publishes.
 *
 * The publishable set is `docsrs_crates.ts`'s (the members with a `[package.metadata.docs.rs]`
 * table), cross-checked against cargo's own reading of `publish`, and its order comes from
 * `cargo metadata`'s dependency edges, never a list kept here. All of them share the
 * workspace version.
 *
 * Each run:
 *
 * 1. **Preflight**: the set, the version, the order; `--expect-tag v<version>` asserts the
 *    checkout's version is the tag's.
 * 2. **Registry**: every crate's versions, from the crates.io API (`scripts/release/crates_io.ts`)
 *    — a lookup that fails is fatal, never read as "not published". Skipped, and said so,
 *    by the one run that reads none of it: one with `--no-semver-checks`.
 * 3. **Public-API gate**: `cargo semver-checks` per crate, at the crate's docs.rs feature set
 *    named explicitly, against its published baseline. A crate with no published release has
 *    no baseline and is SKIPPED — said loudly, per crate and again in the summary, never
 *    counted as a pass. A version already live grades only with `--bump <level>` (the level
 *    the next release would take); `--no-semver-checks` skips the gate, as loudly.
 * 4. **Packaging**: `cargo publish --workspace --locked --dry-run`, which skips the
 *    `publish = false` members, orders the rest itself, and packages and builds every crate
 *    alone from its tarball, in dependency order, against its siblings' tarballs. First the
 *    overlay unpacks an earlier run left and the target directory's `package/`
 *    (`cargo metadata`'s `target_directory`, so `CARGO_TARGET_DIR` and `build.target-dir`
 *    count) are removed: at an unchanged version cargo reuses both, so a verification would
 *    build the sources of that earlier run, not this tree. The writes are granted beneath
 *    `target/package` and `$HOME/.cargo/registry/src` alone (`scripts/roots/package_state.ts`),
 *    so a target directory or cargo home elsewhere FAILS the run, naming the variable that
 *    moved it, rather than going uncleared. `--no-package` skips it, for a run that only
 *    grades the public API (`scripts/publish.ts`'s Step 1b).
 *
 * Usage:
 *   npm run publish:crates                         # the dry run
 *   npm run publish:crates -- --bump minor         # grading this tree as the next minor
 *
 * Flags (after npm's `--`, `npm run publish:crates -- <flags>`, which npm takes: a `--` that
 * reaches the script makes parseArgs reject what follows it):
 *   --expect-tag <tag>   fail unless the workspace version is the tag's (`v<version>`)
 *   --bump <level>       patch | minor | major — the level the next release takes, which
 *                        semver-checks grades an already-live version at, read as cargo
 *                        reads it before 1.0 (a `minor` bump of `0.y.z` may break)
 *   --no-semver-checks   skip the public-API gate (said loudly)
 *   --no-package         skip the packaging, grading the public API alone
 *   --allow-dirty        package a dirty tree
 *
 * Recovery: crates.io never takes a version twice, so a broken release is yanked as a whole set
 * (the siblings pin each other `=x.y.z`) and fixed forward by the next version.
 *
 * Not its job: the version bump and its `=x.y.z` sibling pins (`scripts/publish.ts`), the
 * changelog, tagging, publishing.
 *
 * Its reach (`PublishCratesDeps`, built by `scripts/roots/publish_crates.ts`): the checkout
 * read-only, and cargo's working directory; `cargo`; the crates.io API; and the cleanup's two
 * directories. Cargo's semver-checks and packaging runs keep the terminal.
 *
 * @module
 */

import { basename, join, relative } from 'node:path';
import { parseArgs } from 'node:util';

import type { FsReadDir } from '@fuzdev/gro/fs.ts';
import type { SpawnProgram } from '@fuzdev/gro/spawn.ts';

import { docs_rs_crates } from './docsrs_crates.ts';
import {
	clear_package_state,
	crates_publish_order,
	crates_semver_plan,
	is_overlay_parent,
	type MetadataPackage,
	type PackageStateDeps,
	semver_checks_args
} from './release/crates.ts';
import {
	cargo_publish_args,
	crate_version_state,
	type CratesIoDeps,
	crates_io_versions,
	type PublishedVersions
} from './release/crates_io.ts';
import { type Ended, program_capture, to_ended } from './release/program.ts';
import {
	CARGO_PATH,
	cargo_workspace_version,
	is_bump_level,
	version_tag
} from './release/version.ts';

/** What `run_publish_crates` reaches. */
export interface PublishCratesDeps {
	/** The checkout, read for its manifests, and cargo's working directory. */
	checkout: FsReadDir;
	/** `cargo`, or `null` when there's none, which each call reports as not found. */
	cargo: SpawnProgram | null;
	/** The crates.io API. */
	registry: CratesIoDeps;
	/** `$CARGO_HOME/registry/src`, as the output names it. */
	registry_src_path: string;
	/** The cleanup's two directories, opened for each run of it, from cargo's
	 * `target_directory`. */
	open_package_state: (target_directory: string) => Promise<PackageStateDeps>;
	/** Writes a line to stdout. */
	print: (line: string) => void;
	/** Writes a line to stderr. */
	print_error: (line: string) => void;
}

/** Thrown by `fail` once it has printed, so `run_publish_crates` exits 1. */
class PublishCratesFailure extends Error {}

/** The flags `run_publish_crates` takes (module doc). */
interface PublishCratesArgs {
	'expect-tag'?: string;
	bump?: string;
	'no-semver-checks'?: boolean;
	'no-package'?: boolean;
	'allow-dirty'?: boolean;
}

/**
 * Dry-run the crates publish (module doc).
 * @param argv - the flags
 * @returns the exit code: `1` when a preflight refuses, the packaging fails, or a crate fails
 *   the public-API gate, else `0`
 * @throws `TypeError` - for a flag `parseArgs` refuses
 */
export async function run_publish_crates(
	deps: PublishCratesDeps,
	argv: ReadonlyArray<string>
): Promise<number> {
	const { values: args } = parseArgs({
		args: [...argv],
		options: {
			'expect-tag': { type: 'string' },
			bump: { type: 'string' },
			'no-semver-checks': { type: 'boolean' },
			'no-package': { type: 'boolean' },
			'allow-dirty': { type: 'boolean' }
		}
	});
	try {
		return await publish_crates(deps, args);
	} catch (error) {
		if (error instanceof PublishCratesFailure) return 1;
		throw error;
	}
}

async function publish_crates(deps: PublishCratesDeps, args: PublishCratesArgs): Promise<number> {
	const { checkout, print, print_error } = deps;
	// annotated, so a call narrows like a `throw` (control flow reads only annotated `never`s)
	const fail: (message: string) => never = (message) => {
		print_error(`FAIL: ${message}`);
		throw new PublishCratesFailure(message);
	};

	/** Runs cargo with the terminal attached, stdin included. */
	const cargo_stream = async (cargo_args: Array<string>): Promise<Ended> => {
		if (deps.cargo === null) {
			print_error('cargo: command not found');
			return { success: false, code: 127 };
		}
		return to_ended(await deps.cargo.run(cargo_args, { cwd: checkout }));
	};
	if (args.bump !== undefined && !is_bump_level(args.bump)) {
		fail(`--bump must be patch, minor or major, not "${args.bump}"`);
	}
	const bump = is_bump_level(args.bump) ? args.bump : null;
	if (args['no-package'] && args['no-semver-checks']) {
		fail('--no-package with --no-semver-checks leaves nothing to run');
	}

	// Step 1: preflight

	print('=== publish:crates (dry run) ===');

	const crates = docs_rs_crates((path) => checkout.read_text_sync(path));
	if (crates.length === 0) fail('no workspace crate carries a [package.metadata.docs.rs] table');
	const names = crates.map((c) => c.name);

	const metadata = await program_capture(
		deps.cargo,
		'cargo',
		['metadata', '--no-deps', '--format-version', '1', '--locked'],
		{ cwd: checkout }
	);
	if (!metadata.success) fail(`cargo metadata --locked failed:\n${metadata.err}`);
	const { packages, target_directory } = JSON.parse(metadata.out) as {
		packages: Array<MetadataPackage>;
		target_directory: string;
	};

	// cargo's reading of the publishable set must be docsrs_crates.ts's (package:audit grades the
	// same; asked again here because this is the step that publishes)
	const cargo_publishable = packages.filter((p) => p.publish === null).map((p) => p.name);
	const drift = [
		...cargo_publishable.filter((n) => !names.includes(n)),
		...names.filter((n) => !cargo_publishable.includes(n))
	];
	if (drift.length > 0) {
		fail(`cargo's publishable set and docsrs_crates.ts's disagree on ${drift.join(', ')}`);
	}

	const version = cargo_workspace_version(await checkout.read_text(CARGO_PATH));
	if (version === null) fail(`no [workspace.package] version in ${CARGO_PATH}`);
	const off_version = packages.filter((p) => names.includes(p.name) && p.version !== version);
	if (off_version.length > 0) {
		fail(
			`every publishable crate takes the workspace version ${version}: ` +
				off_version.map((p) => `${p.name} is ${p.version}`).join(', ')
		);
	}
	if (args['expect-tag'] !== undefined && args['expect-tag'] !== version_tag(version)) {
		fail(
			`the workspace version v${version} does not match the tag ${args['expect-tag']} — ` +
				'the checkout and the tag disagree'
		);
	}

	const ordered = crates_publish_order(packages, names);
	if (!ordered.ok) fail(ordered.error);
	const { order } = ordered;
	print(
		`  version ${version}; ${order.length} crates, in dependency order (cargo orders its own ` +
			`uploads): ${order.join(' → ')}`
	);

	// Step 2: registry

	// the one run that reads nothing from the registry: no gate decision to make
	const registry_needed = !args['no-semver-checks'];

	/** Every crate's published versions; fails the run on any lookup error. */
	const read_registry = async (): Promise<Map<string, PublishedVersions>> => {
		const answers = new Map<string, PublishedVersions>();
		for (const name of order) {
			const answer = await crates_io_versions(deps.registry, name);
			if (!answer.ok) fail(`${answer.error}\n  no publish or gate decision is made without it`);
			answers.set(name, answer.versions);
		}
		return answers;
	};

	let published = new Map<string, PublishedVersions>();
	if (!registry_needed) {
		print('\n=== Registry (crates.io API) — SKIPPED: --no-semver-checks reads nothing from it ===');
	} else {
		print('\n=== Registry (crates.io API) ===');
		published = await read_registry();
	}
	for (const [name, versions] of published) {
		const state = crate_version_state(versions, version);
		print(
			`  ${name}: ${versions === null ? 'not on crates.io' : `${versions.length} version(s) on crates.io`}` +
				`; v${version} ${state}`
		);
		if (state === 'yanked') {
			print_error(
				`  WARN: ${name}@${version} is yanked — its number is taken, so it is not republished`
			);
		}
	}

	// Step 3: public-API gate

	const semver_failed: Array<string> = [];
	const semver_skipped: Array<string> = [];
	if (args['no-semver-checks']) {
		print_error('\n=== Public-API gate — SKIPPED (--no-semver-checks) ===');
		print_error("  ⚠ cargo semver-checks did NOT run: no crate's public API was graded");
		semver_skipped.push(...order);
	} else {
		print('\n=== Public-API gate (cargo semver-checks, docs.rs feature sets) ===');
		const tool = await program_capture(deps.cargo, 'cargo', ['semver-checks', '--version'], {
			cwd: checkout
		});
		if (!tool.success) {
			fail(
				'cargo semver-checks is not installed (`cargo install --locked cargo-semver-checks`); ' +
					'--no-semver-checks skips the gate'
			);
		}
		print(`  ${tool.out}`);
		const by_name = new Map(crates.map((c) => [c.name, c]));
		for (const name of order) {
			const plan = crates_semver_plan(published.get(name)!, version, bump);
			if (plan.kind === 'skip') {
				print_error(`  ⚠ SKIP ${name}: ${plan.reason} — its public API is NOT graded`);
				semver_skipped.push(name);
				continue;
			}
			const semver_args = semver_checks_args(name, by_name.get(name)!, plan);
			print(`\n  cargo ${semver_args.join(' ')}`);
			const run = await cargo_stream(semver_args);
			if (!run.success) semver_failed.push(name);
		}
	}

	// Step 4: publish

	/** Clear what an earlier packaging at this version left for cargo to reuse (see the module
	 * doc), failing the run on anything it cannot remove — a directory outside the grant included. */
	const clear_stale_packaging = async (): Promise<void> => {
		const registry_src = deps.registry_src_path;
		const package_dir = join(target_directory, 'package');
		let removed: Array<string>;
		try {
			removed = await clear_package_state(await deps.open_package_state(target_directory), {
				package_dir,
				registry_src,
				names: order,
				version
			});
		} catch (error) {
			fail(
				`could not clear the stale packaging state (${package_dir}, ${registry_src}): ${String(error)}` +
					'\n  a target directory or cargo home outside its grant is refused, not skipped'
			);
		}
		const overlays = removed.filter((path) => path.startsWith(registry_src));
		const parents = overlays.filter((path) => is_overlay_parent(basename(path))).length;
		print(
			removed.length === 0
				? '  no stale packaging state to clear'
				: '  cleared stale packaging state: ' +
						(removed.includes(package_dir)
							? `${relative(checkout.path, package_dir) || package_dir}, `
							: '') +
						`${overlays.length - parents} overlay unpack(s) of v${version} and ${parents} emptied ` +
						`overlay dir(s) under ${registry_src}`
		);
	};

	const package_skipped = args['no-package'] === true;
	let publish_ok = true;
	if (package_skipped) {
		print('\n=== Packaging — SKIPPED (--no-package) ===');
	} else {
		print('\n=== Packaging (cargo publish --workspace --dry-run) ===');
		await clear_stale_packaging();
		const publish_args = cargo_publish_args({
			dry_run: true,
			allow_dirty: args['allow-dirty'] === true,
			exclude: []
		});
		print(`  cargo ${publish_args.join(' ')}`);
		const run = await cargo_stream(publish_args);
		publish_ok = run.success;
		if (!run.success) print_error(`  FAIL: cargo publish --dry-run exited ${run.code}`);
	}

	// Summary: the skips get the last word, so a gate that graded nothing is never a quiet pass

	print('\n=== Summary ===');
	print(
		`  packaging: ${package_skipped ? 'SKIPPED (--no-package)' : publish_ok ? 'dry run OK' : 'FAILED'}` +
			` (v${version}, ${order.length} crates)`
	);
	const graded = order.length - semver_skipped.length;
	print(
		`  semver-checks: ${graded} graded, ${semver_failed.length} failed` +
			(semver_failed.length > 0 ? ` (${semver_failed.join(', ')})` : '')
	);
	if (semver_skipped.length > 0) {
		print_error(
			`  ⚠ semver-checks SKIPPED ${semver_skipped.length} of ${order.length} crate(s): ` +
				`${semver_skipped.join(', ')} — their public API was NOT graded`
		);
	}
	return !publish_ok || semver_failed.length > 0 ? 1 : 0;
}
