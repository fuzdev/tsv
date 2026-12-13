import { deepStrictEqual, ok } from 'node:assert';

import { test } from 'vitest';

import {
	cargo_publish_args,
	cargo_publish_rate_limit,
	crate_version_state,
	CRATES_IO_USER_AGENT,
	crates_io_versions,
	wetrun_checkout_refusals
} from './crates_io.ts';

/** A fake registry: answers each URL from `routes`, recording the requests it gets. */
const fake_fetch = (routes: Record<string, () => Response>) => {
	const requests: Array<{ url: string; agent: string | null }> = [];
	return {
		requests,
		fetch: (url: string, init: RequestInit): Promise<Response> => {
			requests.push({ url, agent: new Headers(init.headers).get('User-Agent') });
			const route = routes[url];
			if (!route) return Promise.reject(new TypeError('network unreachable'));
			return Promise.resolve(route());
		}
	};
};

const json =
	(body: unknown, status = 200) =>
	() =>
		new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });

const API = 'https://crates.io/api/v1/crates';

test('crates_io_versions reads a crate, a missing crate, and refuses everything else', async () => {
	const registry = fake_fetch({
		[`${API}/tsv_lang`]: json({
			crate: { name: 'tsv_lang' },
			versions: [
				{ num: '0.8.0', yanked: false, extra: 1 },
				{ num: '0.7.1', yanked: true }
			]
		}),
		[`${API}/tsv_ts`]: json({ errors: [{ detail: 'crate `tsv_ts` does not exist' }] }, 404),
		[`${API}/tsv_css`]: json({ errors: [] }, 500),
		[`${API}/tsv_html`]: () => new Response('<html>', { status: 200 }),
		[`${API}/tsv_ignore`]: json({ crate: {} })
	});
	deepStrictEqual(await crates_io_versions(registry, 'tsv_lang'), {
		ok: true,
		versions: [
			{ num: '0.8.0', yanked: false },
			{ num: '0.7.1', yanked: true }
		]
	});
	deepStrictEqual(await crates_io_versions(registry, 'tsv_ts'), { ok: true, versions: null });
	for (const name of ['tsv_css', 'tsv_html', 'tsv_ignore', 'tsv_cli']) {
		const answer = await crates_io_versions(registry, name);
		ok(!answer.ok, `${name} must be an error`);
		ok(answer.error.includes(`${API}/${name}`), answer.error);
	}
	ok(registry.requests.every((r) => r.agent === CRATES_IO_USER_AGENT));
});

test("crates_io_versions names a failed fetch's cause, which Node's fetch keeps off its message", async () => {
	// the shapes a failed fetch takes: a DNS failure, every address of a host refusing, an
	// aggregate with its own message, and a failure with no cause
	const refused = (address: string) => new Error(`connect ECONNREFUSED ${address}:443`);
	for (const [thrown, expected] of [
		[
			new TypeError('fetch failed', { cause: new Error('getaddrinfo EAI_AGAIN crates.io') }),
			'TypeError: fetch failed (cause: Error: getaddrinfo EAI_AGAIN crates.io)'
		],
		[
			new TypeError('fetch failed', {
				cause: new AggregateError([refused('::1'), refused('127.0.0.1')])
			}),
			'TypeError: fetch failed (cause: Error: connect ECONNREFUSED ::1:443; ' +
				'Error: connect ECONNREFUSED 127.0.0.1:443)'
		],
		[
			new TypeError('fetch failed', { cause: new AggregateError([], 'all refused') }),
			'TypeError: fetch failed (cause: AggregateError: all refused)'
		],
		[new TypeError('network unreachable'), 'TypeError: network unreachable']
	] as const) {
		const answer = await crates_io_versions({ fetch: () => Promise.reject(thrown) }, 'tsv_lang');
		deepStrictEqual(answer, { ok: false, error: `GET ${API}/tsv_lang failed: ${expected}` });
	}
});

test('crate_version_state: missing, live, and a yanked version still taken', () => {
	const versions = [
		{ num: '0.8.0', yanked: false },
		{ num: '0.7.1', yanked: true }
	];
	deepStrictEqual(crate_version_state(versions, '0.8.0'), 'live');
	deepStrictEqual(crate_version_state(versions, '0.7.1'), 'yanked');
	deepStrictEqual(crate_version_state(versions, '0.8.1'), 'missing');
	deepStrictEqual(crate_version_state(null, '0.8.0'), 'missing');
});

test('cargo_publish_args excludes the live crates', () => {
	deepStrictEqual(cargo_publish_args({ dry_run: true, allow_dirty: false, exclude: [] }), [
		'publish',
		'--workspace',
		'--locked',
		'--dry-run'
	]);
	deepStrictEqual(
		cargo_publish_args({ dry_run: false, allow_dirty: false, exclude: ['tsv_lang', 'tsv_html'] }),
		['publish', '--workspace', '--locked', '--exclude', 'tsv_lang', '--exclude', 'tsv_html']
	);
});

test('cargo_publish_rate_limit reads the 429 and its retry time', () => {
	const stderr =
		'error: failed to publish to registry at https://crates.io\n\nCaused by:\n' +
		'  the remote server responded with an error (status 429 Too Many Requests): You have ' +
		'published too many new crates in a short period of time. Please try again after ' +
		'Thu, 29 Oct 2026 12:34:56 GMT or email help@crates.io to have your limit increased.';
	const limited = cargo_publish_rate_limit(stderr);
	ok(limited.limited);
	deepStrictEqual(limited.retry_at?.toISOString(), '2026-10-29T12:34:56.000Z');
	const no_time = cargo_publish_rate_limit('(status 429 Too Many Requests): slow down');
	deepStrictEqual(no_time, { limited: true, retry_at: null });
	deepStrictEqual(cargo_publish_rate_limit('error: failed to verify package tarball (429 files)'), {
		limited: false
	});
	deepStrictEqual(
		cargo_publish_rate_limit('the remote server responded with an error (status 403 Forbidden)'),
		{
			limited: false
		}
	);
});

test('wetrun_checkout_refusals: only a clean checkout of the version tag publishes', () => {
	const at = 'a'.repeat(40);
	deepStrictEqual(
		wetrun_checkout_refusals({ version: '0.8.0', head: at, tag_commit: at, status_lines: [] }),
		[]
	);
	const off = wetrun_checkout_refusals({
		version: '0.8.0',
		head: 'b'.repeat(40),
		tag_commit: at,
		status_lines: []
	});
	deepStrictEqual(off.length, 1);
	ok(off[0]!.includes('is not v0.8.0'), off[0]);
	const no_tag = wetrun_checkout_refusals({
		version: '0.8.0',
		head: at,
		tag_commit: null,
		status_lines: []
	});
	ok(no_tag.length === 1 && no_tag[0]!.includes('no local tag v0.8.0'), no_tag[0]);
	const dirty = wetrun_checkout_refusals({
		version: '0.8.0',
		head: at,
		tag_commit: at,
		status_lines: [' M Cargo.toml', '?? stray.rs']
	});
	ok(dirty.length === 1 && dirty[0]!.includes('?? stray.rs'), dirty[0]);
	deepStrictEqual(
		wetrun_checkout_refusals({ version: '0.8.0', head: null, tag_commit: at, status_lines: ['x'] })
			.length,
		2
	);
});
