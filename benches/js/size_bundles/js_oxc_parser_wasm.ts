/**
 * Size-bundle entry: the JS of oxc-parser in a browser — the wasi binding's browser entry and the `wrap.js` the row decodes through.
 *
 * Never executed by the harness: `lib/binary_sizes.ts` bundles it (`deno bundle`, minified, binaries
 * external) and adds the result to its row as `js_bytes`.
 */

export * as binding from '@oxc-parser/binding-wasm32-wasi/parser.wasi-browser.js';
export * as wrap from 'oxc-parser/src-js/wrap.js';
