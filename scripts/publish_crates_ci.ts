/**
 * Publish the crates from the release workflow, by crates.io trusted publishing — the
 * credentialed half of `publish:crates`. The workflow's `crates` job runs
 * `scripts/publish_crates.ts` first, a dry run with no token (packaging, the public-API gate);
 * this runs after it, in the `publish_crates` job, holding the short-lived token
 * `rust-lang/crates-io-auth-action` mints, so it loads no package
 * (`scripts/no_package_closure_test.ts`) and runs nothing but `git` and `cargo`.
 *
 * It reads the publishable set (`docs_rs_crates`) and the workspace version, refuses unless
 * the checkout is the version's tag and clean (`wetrun_checkout_refusals`), asks crates.io
 * which crates are already live at the version, and runs `cargo publish --workspace --locked`
 * leaving those out — so a re-run of the job after a partial publish publishes only what is
 * missing. A rate-limited publish stops, naming when to re-run; it never sleeps in a job.
 *
 * A dry run unless `--wetrun`, like `release`, `publish:npm` and `publish:crates`: a dry run
 * reads the registry and prints the `cargo publish` it would run, running none. A `--wetrun`
 * needs `--expect-tag v<version>`, the tag the run is for.
 *
 * Usage: node scripts/roots/publish_crates_ci.ts [--wetrun] [--expect-tag v<version>]
 *
 * @module
 */

import { join } from 'node:path';
import { parseArgs } from 'node:util';

import { docs_rs_crates } from './docsrs_crates.ts';
import {
	cargo_publish_args,
	cargo_publish_rate_limit,
	crate_version_state,
	type CratesIoDeps,
	crates_io_versions,
	wetrun_checkout_refusals
} from './release/crates_io.ts';
import type { CapturedRun } from './release/node_host.ts';
import { CARGO_PATH, cargo_workspace_version, version_tag } from './release/version.ts';

/** What `run_publish_crates_ci` reaches. */
export interface PublishCratesCiDeps {
	/** The checkout's path: the manifests beneath it, and where `git` and `cargo` run. */
	checkout: string;
	/** Reads a file by its absolute path. */
	read_text_sync: (path: string) => string;
	/** One `git` run in the checkout, its output captured. */
	git: (args: Array<string>) => Promise<CapturedRun>;
	/** One `cargo` run in the checkout, its output captured, with the whole environment (the
	 * publish reads `CARGO_REGISTRY_TOKEN` from it). */
	cargo: (args: Array<string>) => Promise<CapturedRun>;
	/** The crates.io API. */
	registry: CratesIoDeps;
	/** Prints a line to stdout. */
	print: (line: string) => void;
	/** Prints a line to stderr. */
	print_error: (line: string) => void;
}

/** A refusal that ends the run with exit 1, its lines already printed. */
class PublishCratesCiExit extends Error {}

/**
 * Publish the crates not yet live at the workspace version, or dry-run it (module doc).
 * @returns the exit code: 0 once every crate is live (or, in a dry run, the plan is printed); 1
 *   for a missing `--expect-tag` on a `--wetrun`, a tag the version disagrees with, a checkout
 *   that is not the tag's clean source, a registry read that fails, or a failed or
 *   rate-limited `cargo publish`
 * @throws `TypeError` - for a flag `parseArgs` refuses
 */
export async function run_publish_crates_ci(
	deps: PublishCratesCiDeps,
	argv: Array<string>
): Promise<number> {
	const { values: args } = parseArgs({
		args: argv,
		options: {
			wetrun: { type: 'boolean' },
			'expect-tag': { type: 'string' }
		}
	});
	try {
		await publish(deps, args);
		return 0;
	} catch (error) {
		if (error instanceof PublishCratesCiExit) return 1;
		throw error;
	}
}

const publish = async (
	deps: PublishCratesCiDeps,
	args: { wetrun?: boolean; 'expect-tag'?: string }
): Promise<void> => {
	const wetrun = args.wetrun === true;
	const fail = (...lines: Array<string>): never => {
		for (const line of lines) deps.print_error(line);
		throw new PublishCratesCiExit();
	};
	const read = (path: string): string => deps.read_text_sync(join(deps.checkout, path));

	if (wetrun && args['expect-tag'] === undefined) {
		fail('FAIL: --wetrun needs --expect-tag v<version>, the tag this publish is for');
	}

	const names = docs_rs_crates(read).map((c) => c.name);
	if (names.length === 0)
		fail('FAIL: no workspace crate carries a [package.metadata.docs.rs] table');
	const version = cargo_workspace_version(read(CARGO_PATH));
	if (version === null) return fail(`FAIL: no [workspace.package] version in ${CARGO_PATH}`);
	const tag = version_tag(version);
	if (args['expect-tag'] !== undefined && args['expect-tag'] !== tag) {
		fail(
			`FAIL: the workspace version v${version} does not match the tag ${args['expect-tag']} — ` +
				'the checkout and the tag disagree'
		);
	}
	deps.print(
		`publish:crates:ci (${wetrun ? 'WETRUN — publishes to crates.io' : 'dry run'}) at ${tag}`
	);

	// The crates must be the source of the release they are versioned as: HEAD at the tag's
	// commit, nothing beside it in the tree (cargo packages untracked files too).
	if (wetrun) {
		const head = await deps.git(['rev-parse', 'HEAD']);
		const tag_commit = await deps.git(['rev-parse', '--verify', '--quiet', `${tag}^{commit}`]);
		const status = await deps.git(['status', '--porcelain']);
		if (status.code !== 0) fail('FAIL: git status failed:', status.stderr.trim());
		const refusals = wetrun_checkout_refusals({
			version,
			head: head.code === 0 ? head.stdout.trim() : null,
			tag_commit: tag_commit.code === 0 ? tag_commit.stdout.trim() : null,
			status_lines: status.stdout.split('\n').filter((line) => line !== '')
		});
		if (refusals.length > 0) fail('FAIL: refusing to publish:', ...refusals.map((r) => `  ${r}`));
		deps.print(`  checkout is ${tag}, clean`);
	}

	// Which crates are live: a yanked version still holds its number, so it is left out too.
	const live: Array<string> = [];
	const missing: Array<string> = [];
	for (const name of names) {
		const answer = await crates_io_versions(deps.registry, name);
		if (!answer.ok) fail(`FAIL: ${answer.error}`, '  no publish decision is made without it');
		const state = crate_version_state(answer.ok ? answer.versions : null, version);
		deps.print(`  ${name}@${version}: ${state}`);
		if (state === 'missing') missing.push(name);
		else live.push(name);
	}
	if (missing.length === 0) {
		deps.print(`every crate is live at v${version} — nothing to publish`);
		return;
	}

	const publish_args = cargo_publish_args({ dry_run: false, allow_dirty: false, exclude: live });
	deps.print(`cargo ${publish_args.join(' ')}`);
	if (!wetrun) {
		deps.print(`DRY-RUN: would publish ${missing.join(', ')} at v${version}; ran nothing`);
		return;
	}
	const run = await deps.cargo(publish_args);
	if (run.stdout.trim() !== '') deps.print(run.stdout.trimEnd());
	if (run.stderr.trim() !== '') deps.print_error(run.stderr.trimEnd());
	if (run.code === 0) {
		deps.print(`published ${missing.join(', ')} at v${version}`);
		return;
	}
	const limit = cargo_publish_rate_limit(run.stderr);
	if (limit.limited) {
		fail(
			`STOPPED at crates.io's rate limit — re-run this job after ${
				limit.retry_at?.toUTCString() ?? 'the time crates.io names above'
			}: it publishes only the crates not yet live`
		);
	}
	fail(`FAIL: cargo publish exited ${run.code}`);
};
