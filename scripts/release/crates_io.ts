/**
 * The crates.io questions a release asks, and the publish decisions read from their answers:
 * which versions are live, the `cargo publish` arguments that leave them out, whether a failed
 * publish hit the rate limit, and whether a checkout may publish. On no package at all, since
 * the release workflow's credentialed crates publish loads none (`scripts/publish_crates_ci.ts`,
 * `scripts/no_package_closure_test.ts`); the registry is reached only through an injected
 * `fetch`, so every decision here is unit-tested offline (`crates_io_test.ts`).
 *
 * @module
 */

import type { Result } from './result.ts';
import { version_tag } from './version.ts';

/** The crates.io web API. Liveness is read here, not from the sparse index: the index is
 * served through a CDN that can lag a publish, while the API answers from the database. */
export const CRATES_IO_API = 'https://crates.io/api/v1/crates';

/** crates.io refuses API requests that carry no identifying `User-Agent`. */
export const CRATES_IO_USER_AGENT = 'tsv-release (https://github.com/fuzdev/tsv)';

/** crates.io's per-account limit on publishing NEW crates: a burst, then one per interval.
 * A first publish of more crates than the burst stops part-way and resumes later. New
 * VERSIONS of existing crates have a far larger burst that a release stays inside. */
export const NEW_CRATE_BURST = 5;
export const NEW_CRATE_INTERVAL_MINUTES = 10;

/** The capability the registry questions need: `fetch`, injected so tests answer offline. */
export interface CratesIoDeps {
	fetch: (url: string, init: RequestInit) => Promise<Response>;
}

/** One published version of a crate. */
export interface PublishedVersion {
	num: string;
	yanked: boolean;
}

/** Every version crates.io holds for one crate; `null` when the crate does not exist there. */
export type PublishedVersions = Array<PublishedVersion> | null;

/**
 * A failed `fetch` as one line, with its cause: Node's `fetch` throws `TypeError: fetch failed`
 * and keeps why on `cause` (a DNS failure, a refused connection), which `String` drops. A cause
 * with no message of its own, like the `AggregateError` of a host whose every address refused,
 * reads as the errors it holds.
 */
const format_fetch_error = (error: unknown): string => {
	const cause: unknown = error instanceof Error ? error.cause : undefined;
	if (cause === undefined) return String(error);
	const why =
		cause instanceof AggregateError && cause.message === ''
			? cause.errors.map(String).join('; ')
			: String(cause);
	return `${String(error)} (cause: ${why})`;
};

/**
 * Every version crates.io holds for `name`, or `null` when no such crate exists (a 404). Any
 * other answer — a network failure, a 5xx, a 403 for a missing `User-Agent`, a body that is
 * not the expected shape — is an error: no publish or gate decision may be made without the
 * answer.
 */
export const crates_io_versions = async (
	deps: CratesIoDeps,
	name: string
): Promise<Result<{ versions: PublishedVersions }>> => {
	const url = `${CRATES_IO_API}/${encodeURIComponent(name)}`;
	let response: Response;
	try {
		response = await deps.fetch(url, {
			headers: { 'User-Agent': CRATES_IO_USER_AGENT, Accept: 'application/json' }
		});
	} catch (error) {
		return { ok: false, error: `GET ${url} failed: ${format_fetch_error(error)}` };
	}
	if (response.status === 404) {
		await response.body?.cancel();
		return { ok: true, versions: null };
	}
	const text = await response.text();
	if (response.status !== 200) {
		return { ok: false, error: `GET ${url} answered ${response.status}: ${text.slice(0, 500)}` };
	}
	let body: unknown;
	try {
		body = JSON.parse(text);
	} catch {
		return { ok: false, error: `GET ${url} answered 200 with a body that is not JSON` };
	}
	const versions = (body as { versions?: unknown }).versions;
	if (
		!Array.isArray(versions) ||
		!versions.every(
			(v) =>
				typeof v === 'object' &&
				v !== null &&
				typeof (v as PublishedVersion).num === 'string' &&
				typeof (v as PublishedVersion).yanked === 'boolean'
		)
	) {
		return { ok: false, error: `GET ${url} answered 200 without a versions list` };
	}
	return {
		ok: true,
		versions: versions.map((v: PublishedVersion) => ({ num: v.num, yanked: v.yanked }))
	};
};

/** Where `version` stands on crates.io: never published, live, or published and yanked. A
 * yanked version still occupies its number — crates.io never takes the same version twice —
 * so a publish treats it as live. */
export type VersionState = 'missing' | 'live' | 'yanked';

export const crate_version_state = (versions: PublishedVersions, version: string): VersionState => {
	const found = versions?.find((v) => v.num === version);
	if (!found) return 'missing';
	return found.yanked ? 'yanked' : 'live';
};

/** `cargo publish` arguments over the workspace (cargo skips its `publish = false` members and
 * orders the rest itself), leaving out the crates already live. */
export const cargo_publish_args = (options: {
	dry_run: boolean;
	allow_dirty: boolean;
	exclude: ReadonlyArray<string>;
}): Array<string> => [
	'publish',
	'--workspace',
	'--locked',
	...(options.dry_run ? ['--dry-run'] : []),
	...(options.allow_dirty ? ['--allow-dirty'] : []),
	...options.exclude.flatMap((name) => ['--exclude', name])
];

/**
 * Whether a failed `cargo publish` hit crates.io's rate limit, and when it may go on. Cargo
 * reports the registry's answer as `status 429 Too Many Requests`, whose body names the time
 * (`Please try again after <HTTP date>`); `retry_at` is null when a limited answer names none.
 */
export const cargo_publish_rate_limit = (
	stderr: string
): { limited: false } | { limited: true; retry_at: Date | null } => {
	if (!/status 429\b|too many requests/i.test(stderr)) return { limited: false };
	const after =
		/try again after ([A-Za-z]{3}, \d{1,2} [A-Za-z]{3} \d{4} \d{2}:\d{2}:\d{2} GMT)/.exec(stderr);
	const retry_at = after ? new Date(after[1]!) : null;
	return {
		limited: true,
		retry_at: retry_at !== null && !Number.isNaN(retry_at.getTime()) ? retry_at : null
	};
};

/** Why a `--wetrun` may not publish from this checkout, empty when it may: the crates must be
 * the source of the release they are versioned as, so HEAD must be the commit the version's
 * tag names (a tag missing locally refuses too — fetch it), and the tree must be clean
 * (untracked files included, since cargo packages them). */
export const wetrun_checkout_refusals = (checkout: {
	version: string;
	head: string | null;
	tag_commit: string | null;
	status_lines: ReadonlyArray<string>;
}): Array<string> => {
	const tag = version_tag(checkout.version);
	const refusals: Array<string> = [];
	if (checkout.head === null) refusals.push('cannot read HEAD (git rev-parse HEAD failed)');
	if (checkout.tag_commit === null) {
		refusals.push(`no local tag ${tag} — the version is published from its tag (git fetch --tags)`);
	} else if (checkout.head !== null && checkout.head !== checkout.tag_commit) {
		refusals.push(
			`HEAD ${checkout.head.slice(0, 12)} is not ${tag} (${checkout.tag_commit.slice(0, 12)}) — ` +
				`check out the tag: crates published at v${checkout.version} must be its source`
		);
	}
	if (checkout.status_lines.length > 0) {
		refusals.push(
			`the tree is not clean (${checkout.status_lines.length} path(s) in git status), ` +
				`so it is not ${tag}'s source:\n    ${checkout.status_lines.join('\n    ')}`
		);
	}
	return refusals;
};
