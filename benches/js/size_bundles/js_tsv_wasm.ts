/**
 * Size-bundle entry: the JS of `@fuzdev/tsv-wasm` in a browser — its root and `./parse` entries, from the staged package (`build:npm:all`).
 *
 * Never executed by the harness: `lib/binary_sizes.ts` bundles it (`deno bundle`, minified, binaries
 * external) and adds the result to its row as `js_bytes`.
 */

export * as root from '../../../crates/tsv_wasm/pkg/all/npm/browser.js';
export * as parse from '../../../crates/tsv_wasm/pkg/all/npm/parse_browser.js';
