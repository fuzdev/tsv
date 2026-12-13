/**
 * The CI crates publish over a fake checkout, fake `git` and `cargo`, and a fake crates.io: the
 * tag and checkout refusals, the registry reading (live, missing, yanked, a failed read), the
 * `cargo publish` it runs and what it leaves out, a dry run that runs nothing, and a
 * rate-limited or failed publish. Every capability is a fake, so the real publish path is safe
 * to drive here (`scripts/no_package_closure_test.ts` holds this suite to that).
 */

import { deepStrictEqual, rejects, strictEqual } from 'node:assert';
import { join } from 'node:path';
import { describe, test } from 'vitest';

import { type PublishCratesCiDeps, run_publish_crates_ci } from './publish_crates_ci.ts';
import type { CapturedRun } from './release/node_host.ts';

const CHECKOUT = join('/', 'repo');
const VERSION = '1.2.3';
const TAG = `v${VERSION}`;
const HEAD = 'a'.repeat(40);

/** A two-crate workspace: `a` and `b` publish, `x` does not. */
const MANIFESTS: Record<string, string> = {
	'Cargo.toml':
		'[workspace]\nmembers = ["crates/a", "crates/b", "crates/x"]\n\n' +
		`[workspace.package]\nversion = "${VERSION}"\n`,
	'crates/a/Cargo.toml':
		'[package]\nname = "a"\n\n[package.metadata.docs.rs]\nall-features = true\n',
	'crates/b/Cargo.toml': '[package]\nname = "b"\n\n[package.metadata.docs.rs]\nfeatures = ["f"]\n',
	'crates/x/Cargo.toml': '[package]\nname = "x"\npublish = false\n'
};

interface World {
	deps: PublishCratesCiDeps;
	git: Array<Array<string>>;
	cargo: Array<Array<string>>;
	urls: Array<string>;
	out: Array<string>;
	err: Array<string>;
}

/** A fake world: each crate's versions on crates.io (`null` for a crate it lacks), the tag's
 * commit, the status lines, and what `cargo` answers. */
const fake_world = (
	options: {
		registry?: Record<string, Array<{ num: string; yanked: boolean }> | null | 'error'>;
		tag_commit?: string | null;
		status?: string;
		cargo?: Partial<CapturedRun>;
		version?: string;
	} = {}
): World => {
	const registry = options.registry ?? { a: [], b: [] };
	const world: World = { deps: undefined!, git: [], cargo: [], urls: [], out: [], err: [] };
	const manifests = { ...MANIFESTS };
	if (options.version !== undefined) {
		manifests['Cargo.toml'] = manifests['Cargo.toml']!.replace(VERSION, options.version);
	}
	world.deps = {
		checkout: CHECKOUT,
		read_text_sync: (path) => {
			const text = manifests[path.slice(CHECKOUT.length + 1)];
			if (text === undefined) throw new Error(`ENOENT: ${path}`);
			return text;
		},
		git: async (args) => {
			world.git.push(args);
			if (args[0] === 'rev-parse' && args[1] === 'HEAD') {
				return { code: 0, stdout: `${HEAD}\n`, stderr: '' };
			}
			if (args[0] === 'rev-parse') {
				const commit = options.tag_commit === undefined ? HEAD : options.tag_commit;
				return commit === null
					? { code: 1, stdout: '', stderr: '' }
					: { code: 0, stdout: `${commit}\n`, stderr: '' };
			}
			return { code: 0, stdout: options.status ?? '', stderr: '' };
		},
		cargo: async (args) => {
			world.cargo.push(args);
			return { code: 0, stdout: '', stderr: '', ...options.cargo };
		},
		registry: {
			fetch: async (url) => {
				world.urls.push(url);
				const name = url.slice(url.lastIndexOf('/') + 1);
				const versions = registry[name];
				if (versions === 'error') return new Response('down', { status: 503 });
				if (versions === null || versions === undefined) {
					return new Response('', { status: 404 });
				}
				return new Response(JSON.stringify({ versions }), { status: 200 });
			}
		},
		print: (line) => world.out.push(line),
		print_error: (line) => world.err.push(line)
	};
	return world;
};

const live = (num = VERSION) => [{ num, yanked: false }];
const older = [{ num: '1.2.2', yanked: false }];

describe('a real publish', () => {
	test('checks the checkout, reads every crate, and publishes the missing ones', async () => {
		const world = fake_world({ registry: { a: live(), b: older } });
		strictEqual(await run_publish_crates_ci(world.deps, ['--wetrun', '--expect-tag', TAG]), 0);
		deepStrictEqual(world.git, [
			['rev-parse', 'HEAD'],
			['rev-parse', '--verify', '--quiet', `${TAG}^{commit}`],
			['status', '--porcelain']
		]);
		deepStrictEqual(world.urls, [
			'https://crates.io/api/v1/crates/a',
			'https://crates.io/api/v1/crates/b'
		]);
		deepStrictEqual(world.cargo, [['publish', '--workspace', '--locked', '--exclude', 'a']]);
		deepStrictEqual(world.out, [
			`publish:crates:ci (WETRUN — publishes to crates.io) at ${TAG}`,
			`  checkout is ${TAG}, clean`,
			`  a@${VERSION}: live`,
			`  b@${VERSION}: missing`,
			'cargo publish --workspace --locked --exclude a',
			`published b at v${VERSION}`
		]);
		deepStrictEqual(world.err, []);
	});

	test('a new crate, absent from crates.io, publishes too', async () => {
		const world = fake_world({ registry: { a: null, b: older } });
		strictEqual(await run_publish_crates_ci(world.deps, ['--wetrun', '--expect-tag', TAG]), 0);
		deepStrictEqual(world.cargo, [['publish', '--workspace', '--locked']]);
	});

	test('a yanked version keeps its number, so it is left out', async () => {
		const world = fake_world({ registry: { a: [{ num: VERSION, yanked: true }], b: older } });
		strictEqual(await run_publish_crates_ci(world.deps, ['--wetrun', '--expect-tag', TAG]), 0);
		strictEqual(world.out.includes(`  a@${VERSION}: yanked`), true);
		deepStrictEqual(world.cargo, [['publish', '--workspace', '--locked', '--exclude', 'a']]);
	});

	test('every crate live: nothing to publish, cargo never runs', async () => {
		const world = fake_world({ registry: { a: live(), b: live() } });
		strictEqual(await run_publish_crates_ci(world.deps, ['--wetrun', '--expect-tag', TAG]), 0);
		deepStrictEqual(world.cargo, []);
		strictEqual(world.out.at(-1), `every crate is live at v${VERSION} — nothing to publish`);
	});

	test("a failed publish fails, printing cargo's output", async () => {
		const world = fake_world({ cargo: { code: 101, stdout: 'out\n', stderr: 'error: boom\n' } });
		strictEqual(await run_publish_crates_ci(world.deps, ['--wetrun', '--expect-tag', TAG]), 1);
		strictEqual(world.out.includes('out'), true);
		deepStrictEqual(world.err, ['error: boom', 'FAIL: cargo publish exited 101']);
	});

	test('a rate-limited publish stops, naming when to re-run', async () => {
		const stderr =
			'(status 429 Too Many Requests): Please try again after Thu, 29 Oct 2026 12:34:56 GMT';
		const world = fake_world({ cargo: { code: 101, stderr } });
		strictEqual(await run_publish_crates_ci(world.deps, ['--wetrun', '--expect-tag', TAG]), 1);
		strictEqual(
			world.err.at(-1),
			"STOPPED at crates.io's rate limit — re-run this job after Thu, 29 Oct 2026 12:34:56 GMT: " +
				'it publishes only the crates not yet live'
		);
	});

	test('a registry read that fails stops before cargo runs', async () => {
		const world = fake_world({ registry: { a: older, b: 'error' } });
		strictEqual(await run_publish_crates_ci(world.deps, ['--wetrun', '--expect-tag', TAG]), 1);
		strictEqual(world.err[0], 'FAIL: GET https://crates.io/api/v1/crates/b answered 503: down');
		deepStrictEqual(world.cargo, []);
	});
});

describe('the refusals', () => {
	test('a --wetrun with no --expect-tag is refused before anything is read', async () => {
		const world = fake_world();
		strictEqual(await run_publish_crates_ci(world.deps, ['--wetrun']), 1);
		deepStrictEqual(world.err, [
			'FAIL: --wetrun needs --expect-tag v<version>, the tag this publish is for'
		]);
		deepStrictEqual([world.git, world.urls, world.cargo], [[], [], []]);
	});

	test('a tag the version disagrees with is refused', async () => {
		const world = fake_world({ version: '1.2.4' });
		strictEqual(await run_publish_crates_ci(world.deps, ['--wetrun', '--expect-tag', TAG]), 1);
		deepStrictEqual(world.err, [
			`FAIL: the workspace version v1.2.4 does not match the tag ${TAG} — the checkout and the tag disagree`
		]);
		deepStrictEqual([world.git, world.urls, world.cargo], [[], [], []]);
	});

	test('a checkout off the tag, or a dirty one, is refused before the registry is read', async () => {
		for (const [options, refusal] of [
			[
				{ tag_commit: 'b'.repeat(40) },
				`HEAD ${HEAD.slice(0, 12)} is not ${TAG} (${'b'.repeat(12)})`
			],
			[{ tag_commit: null }, `no local tag ${TAG}`],
			[{ status: '?? stray.txt\n' }, 'the tree is not clean (1 path(s) in git status)']
		] as const) {
			const world = fake_world(options);
			strictEqual(await run_publish_crates_ci(world.deps, ['--wetrun', '--expect-tag', TAG]), 1);
			strictEqual(world.err[0], 'FAIL: refusing to publish:');
			strictEqual(world.err[1]!.startsWith(`  ${refusal}`), true, world.err[1]);
			deepStrictEqual([world.urls, world.cargo], [[], []]);
		}
	});
});

describe('a dry run', () => {
	test('reads the registry and prints the publish, running neither git nor cargo', async () => {
		const world = fake_world({ registry: { a: live(), b: older } });
		strictEqual(await run_publish_crates_ci(world.deps, []), 0);
		deepStrictEqual([world.git, world.cargo], [[], []]);
		deepStrictEqual(world.out, [
			`publish:crates:ci (dry run) at ${TAG}`,
			`  a@${VERSION}: live`,
			`  b@${VERSION}: missing`,
			'cargo publish --workspace --locked --exclude a',
			`DRY-RUN: would publish b at v${VERSION}; ran nothing`
		]);
	});

	test('still refuses a tag the version disagrees with', async () => {
		const world = fake_world();
		strictEqual(await run_publish_crates_ci(world.deps, ['--expect-tag', 'v9.9.9']), 1);
	});
});

describe('arguments', () => {
	test('an unknown flag or a positional throws before anything is read', async () => {
		for (const argv of [['--dry-run'], ['--wet-run'], [TAG], ['--wait']]) {
			const world = fake_world();
			await rejects(run_publish_crates_ci(world.deps, argv), TypeError);
			deepStrictEqual([world.git, world.urls, world.cargo], [[], [], []]);
		}
	});
});
