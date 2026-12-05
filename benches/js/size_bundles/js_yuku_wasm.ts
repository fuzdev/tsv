/**
 * Size-bundle entry: the JS of yuku over its wasm core — `yuku`, handed a core built from
 * `@yuku-toolchain/wasm`'s `yuku.wasm` (a file, the binary its row sizes, so not part of this).
 *
 * Never executed by the harness: `lib/binary_sizes.ts` bundles it (`deno bundle`, minified, binaries
 * and the inlined copy of the wasm core external) and adds the result to its row as `js_bytes`. Its
 * own entry rather than the native row's so the two bundles never write one output file at once.
 */

export * as yuku from 'yuku';
