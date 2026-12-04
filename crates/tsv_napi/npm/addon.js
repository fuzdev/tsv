/**
 * The platform addon `@fuzdev/tsv` loads - internal, in no `exports` entry: the triple
 * resolve, the `require` of `@fuzdev/tsv-<triple>` and its load error, in the one module
 * both entries import (`index.js` for format, strip, imports and `IgnoreStack`; `parse.js`
 * for the parse family), so a process importing both loads the addon once.
 *
 * `.node` binaries have no ESM loader, so the addon is `require`d through `createRequire`
 * (oxc-parser's shape).
 *
 * The loader and the platform package are one release's two halves: the loader pins its
 * platform packages exactly, but an override, a lockfile or a hand install can still pair two
 * releases, and the pair then disagrees silently - a tape this loader's decoder cannot read, a
 * format or strip behaving as another release's facade does not describe. So the load compares
 * the addon's own version (its `addon_version` export, the crate version it was built at) with
 * this package's (`version.js`, written at staging from the same workspace version) and refuses
 * a mismatch, naming both.
 */

import { createRequire } from 'node:module';

import { platform_triple } from './platform.cjs';
import { VERSION } from './version.js';

const require = createRequire(import.meta.url);

/** The platform packages that exist - what the load error reports. Keep in
 * sync with `scripts/build_napi_packages.ts`'s `SUPPORTED_TRIPLES`
 * (`scripts/test_napi_npm.ts` gates the agreement via the generated
 * optionalDependencies). */
const SUPPORTED = [
	'linux-x64-gnu',
	'linux-arm64-gnu',
	'linux-x64-musl',
	'darwin-arm64',
	'darwin-x64',
	'win32-x64'
];

const triple = platform_triple();
let loaded;
try {
	loaded = require(`@fuzdev/tsv-${triple}`);
} catch (cause) {
	// Two different failures share this catch: a platform with no prebuilt
	// package, and a supported platform whose package did not install (a
	// lockfile resolved on another OS, `--omit=optional`, npm's optional-dep
	// bugs). Only the second has a remedy short of switching engines, so name it.
	const remedy = SUPPORTED.includes(triple)
		? `This platform is prebuilt, so the package should have installed with @fuzdev/tsv \u2014 ` +
			`run \`npm i @fuzdev/tsv-${triple}\`, or delete node_modules and the lockfile and ` +
			`reinstall (a lockfile from another platform, or --omit=optional, drops it); ` +
			`@fuzdev/tsv-wasm (universal WASM, same API) needs no native package. `
		: `Prebuilt platforms: ${SUPPORTED.join(', ')}. ` +
			`On an unsupported platform use @fuzdev/tsv-wasm (universal WASM, same API). `;
	throw new Error(
		`@fuzdev/tsv: failed to load the native binding for ${triple} ` +
			`(@fuzdev/tsv-${triple}). ${remedy}Cause: ${cause?.message ?? cause}`,
		{ cause }
	);
}

// An addon from before the check exports no version - an older release by construction.
const addon_version =
	typeof loaded.addon_version === 'function' ? loaded.addon_version() : undefined;
if (addon_version !== VERSION) {
	throw new Error(
		`@fuzdev/tsv: version mismatch \u2014 @fuzdev/tsv is ${VERSION} but its native binding ` +
			`@fuzdev/tsv-${triple} is ${addon_version ?? 'an earlier release (it reports no version)'}. ` +
			`The two must come from the same release: remove any override or resolution that pins ` +
			`@fuzdev/tsv-${triple}, then reinstall (if it persists, delete node_modules and the ` +
			`lockfile first).`
	);
}

/** The platform addon's flat exports. */
export const addon = loaded;

/**
 * One addon export per language, keyed by language - the shape the facade's `create_*_api`
 * takes. `name` spells the export with a `<lang>` placeholder (`'format_<lang>'`).
 *
 * @param {string} name
 * @returns {Record<'svelte' | 'typescript' | 'css', any>}
 */
export const from_addon = (name) =>
	Object.fromEntries(
		['svelte', 'typescript', 'css'].map((language) => [
			language,
			addon[name.replace('<lang>', language)]
		])
	);
