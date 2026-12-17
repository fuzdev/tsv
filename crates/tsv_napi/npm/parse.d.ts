/**
 * Hand-written types for `@fuzdev/tsv/parse` — `@fuzdev/tsv-wasm/parse`'s surface less the WASM
 * lifecycle that entry re-exports (`init`, `init_sync`, `reinstantiate`): the parse family
 * (re-exported from the staged `facade_parse.d.ts`), the AST types it returns (the generated
 * `tsv_ast` re-export, which lives on this entry alone), the `locations.js` helper's functions
 * and types, and the error types a failed result carries.
 *
 * Relative specifiers carry the **`.js`** extension, as in `index.d.ts`.
 */
export type * from './tsv_ast.js';
// `export *`, not `export type *` — the helper's functions AND its types flow through.
export * from './locations.js';

// Re-exported by NAME, so the `tsv_ast` star export above can never ambiguate one away
// (TS2308).
export type {
	SvelteParseOptions,
	TypeScriptParseOptions,
	CssParseOptions,
	ParseSuccess,
	ParseFailure,
	ParseResult
} from './facade_parse.js';
export type { TsvError, TsvParseError, TooDeepError } from './facade_error.js';
export { parse_svelte, parse_typescript, parse_css } from './facade_parse.js';
