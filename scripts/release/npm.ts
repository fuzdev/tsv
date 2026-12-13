/**
 * The npm registry questions a release asks, each run in `cwd` with the terminal's stdin.
 *
 * @module
 */

import type { FsReadDir } from '@fuzdev/gro/fs.ts';
import type { SpawnProgram } from '@fuzdev/gro/spawn.ts';

import { program_capture } from './program.ts';
import type { Result } from './result.ts';

/** `npm`, or `null` when there's none, and where it runs. */
export interface ReleaseNpm {
	program: SpawnProgram | null;
	cwd: FsReadDir;
}

const npm_capture = (npm: ReleaseNpm, args: ReadonlyArray<string>) =>
	program_capture(npm.program, 'npm', args, { cwd: npm.cwd, stdin: 'inherit' });

/**
 * Passed to `npm view`, whose stdout is read as text: npm's `json` setting, from an npmrc or
 * `npm_config_json`, prints it as JSON (`"1.2.3"`), and the command line outranks every other
 * place npm reads it from.
 */
const NO_JSON = '--json=false';

/**
 * Whether `name@version` is on the registry. `npm view` prints the version when it is, and
 * E404 when the package or the version is absent (an exit-0 answer naming anything else is
 * read as absent too); anything else is a lookup failure, which no publish decision may be
 * made without.
 */
export const npm_is_published = async (
	npm: ReleaseNpm,
	name: string,
	version: string
): Promise<Result<{ published: boolean }>> => {
	const view = await npm_capture(npm, ['view', `${name}@${version}`, 'version', NO_JSON]);
	if (view.success) return { ok: true, published: view.out === version };
	if (view.err.includes('E404')) return { ok: true, published: false };
	return { ok: false, error: `npm view ${name}@${version} failed:\n${view.err}` };
};

/** Whether a failed `npm publish --dry-run` failed only because the version is already on the
 * registry, which a dry run of a release that has not bumped yet always is. */
export const npm_error_is_republish = (stderr: string): boolean =>
	/cannot publish over the previously published versions?/i.test(stderr);
