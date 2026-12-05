/**
 * Size-bundle entry: the JS of `yuku-parser`, the front every yuku row calls.
 *
 * Never executed by the harness: `lib/binary_sizes.ts` bundles it (`deno bundle`, minified, binaries
 * external) and adds the result to its row as `js_bytes`.
 */

export * as yuku from 'yuku-parser';
