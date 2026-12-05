/**
 * Size-bundle entry: the JS of `yuku`, the front the native yuku row calls.
 *
 * Never executed by the harness: `lib/binary_sizes.ts` bundles it (`deno bundle`, minified, binaries
 * and the inlined wasm fallback external) and adds the result to its row as `js_bytes`.
 */

export * as yuku from 'yuku';
