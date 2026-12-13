/**
 * The three WASM npm packages a release ships, where `build:packages` stages each: the one list
 * `npm run release` builds and checks locally and `publish:npm` publishes from the release
 * workflow. On no module at all, since `publish:npm` runs in a credentialed job that loads no
 * package (`scripts/no_package_closure_test.ts`).
 *
 * @module
 */

/** One staged WASM package: its npm name and its directory, relative to the checkout. */
export interface WasmPackage {
	name: string;
	dir: string;
}

/** The WASM packages, in publish order. */
export const WASM_PACKAGES: ReadonlyArray<WasmPackage> = [
	{ name: '@fuzdev/tsv-format-wasm', dir: 'crates/tsv_wasm/pkg/format/npm' },
	{ name: '@fuzdev/tsv-parse-wasm', dir: 'crates/tsv_wasm/pkg/parse/npm' },
	{ name: '@fuzdev/tsv-wasm', dir: 'crates/tsv_wasm/pkg/all/npm' }
];
