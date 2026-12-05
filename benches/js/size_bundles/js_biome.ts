/**
 * Size-bundle entry: the JS beside biome's wasm — `@biomejs/js-api` over the bundler-target glue the row loads.
 *
 * Never executed by the harness: `lib/binary_sizes.ts` bundles it (`deno bundle`, minified, binaries
 * external) and adds the result to its row as `js_bytes`.
 */

export * as api from '@biomejs/js-api';
export * as wasm from '@biomejs/wasm-bundler';
