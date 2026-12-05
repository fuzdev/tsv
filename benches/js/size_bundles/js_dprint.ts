/**
 * Size-bundle entry: the dprint plugin host every dprint-family row loads (`@dprint/formatter`), the JS beside the dprint, malva and markup_fmt plugins.
 *
 * Never executed by the harness: `lib/binary_sizes.ts` bundles it (`deno bundle`, minified, binaries
 * external) and adds the result to its row as `js_bytes`.
 */

export * as formatter from '@dprint/formatter';
