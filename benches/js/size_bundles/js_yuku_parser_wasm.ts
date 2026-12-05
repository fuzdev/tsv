/**
 * Size-bundle entry: the JS of yuku over its wasm core — `yuku-parser` plus `@yuku-core/wasm`'s loader.
 *
 * Never executed by the harness: `lib/binary_sizes.ts` bundles it (`deno bundle`, minified, binaries
 * external) and adds the result to its row as `js_bytes`.
 */

export * as yuku from 'yuku-parser';
export * as core from '@yuku-core/wasm';
