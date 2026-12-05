/**
 * Size-bundle entry: the JS of `@fuzdev/tsv` (the N-API loader) — its root and `./parse` entries, from the staged package (`build_napi_packages.ts --loader-only`).
 *
 * Never executed by the harness: `lib/binary_sizes.ts` bundles it (`deno bundle`, minified, binaries
 * external) and adds the result to its row as `js_bytes`.
 */

export * as root from '../../../crates/tsv_napi/pkg/napi/index.js';
export * as parse from '../../../crates/tsv_napi/pkg/napi/parse.js';
