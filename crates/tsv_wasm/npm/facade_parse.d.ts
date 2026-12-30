/**
 * Types for the parse API every parse-capable tsv npm package exports (built by
 * `api_parse.js`'s `create_parse_api`). Every bag here follows the facade's conventions:
 * each key spells
 * `| undefined` on top of `?` (so a consumer's `exactOptionalPropertyTypes` still accepts
 * the forwarded `{sourceType: undefined}`), the non-TypeScript bags declare
 * `sourceType?: undefined` and `dialect?: undefined` rather than omitting them (an empty interface
 * would accept every value the runtime refuses), and the TypeScript bags are standalone rather than
 * `extends` of their base.
 *
 * These declare the PUBLISHED functions — what each package entry re-exports by name
 * from `create_parse_api`'s result — not `api_parse.js`'s own export
 * (`create_parse_api`), which is the entries' plumbing; named apart from it, as the
 * format declarations are from `api.js`, so no resolver reads this file as that module's
 * types. Hand-written, staged into every package that parses.
 *
 * Relative specifiers carry the **`.js`** extension, as in every shipped `.d.ts`: under
 * `moduleResolution: node16`/`nodenext` an extensionless one is TS2834 at the consumer,
 * and TypeScript resolves `./tsv_ast.js` to `./tsv_ast.d.ts`.
 */

import type { TooDeepError, TsvParseError } from './facade_error.js';

/**
 * Options accepted by `parse_svelte`. The parse goal and the dialect are TypeScript's alone, so a
 * set `sourceType` or `dialect` throws; spelling either `undefined` forwards one bag to whichever
 * parser, exactly as the runtime does.
 */
export interface SvelteParseOptions {
	/**
	 * Add per-node `loc` (line/column) and `name_loc` to the span-only tree, built in JS as
	 * the tape is decoded, in `tsv parse --locations`'s key order (`loc` right after `end`,
	 * `name_loc` right after `name`).
	 * @default false
	 */
	locations?: boolean | undefined;
	/**
	 * Not accepted here — Svelte's `<script>` is always a module, so a set `sourceType`
	 * throws. See `TypeScriptParseOptions`.
	 */
	sourceType?: undefined;
	/** Not accepted here — the `lang` attribute names a script's language — so a set one throws. */
	dialect?: undefined;
}

/** Options accepted by `parse_typescript`: `locations`, and a settable `sourceType` and `dialect`. */
export interface TypeScriptParseOptions {
	/**
	 * Add per-node `loc` (line/column) to the span-only tree, built in JS as the tape is
	 * decoded — acorn's `locations: true` exactly, `loc` right after `end`.
	 * @default false
	 */
	locations?: boolean | undefined;
	/**
	 * Parse goal: at `'script'`, `await` is an ordinary identifier, and
	 * `import`/`export`/`import.meta` and a top-level `for await` are syntax errors. A
	 * script is also **sloppy** unless its own `"use strict"` directive prologue makes it
	 * strict, so `with` and the legacy octal literals/escapes parse there; a module is
	 * always strict.
	 * @default 'module'
	 */
	sourceType?: 'script' | 'module' | undefined;
	/**
	 * Whether the source is read as JS or TypeScript, where the two give one text different
	 * meanings: `f(a<b, c>(d))` passes two comparisons to `f` in JS, and one generic call
	 * in TypeScript. A `.js`, `.mjs` or `.cjs` file is `'js'`. Type annotations are accepted
	 * at either value.
	 * @default 'ts'
	 */
	dialect?: 'js' | 'ts' | undefined;
}

/** Options accepted by `parse_css`: `locations` alone. */
export interface CssParseOptions {
	/**
	 * Add per-node `loc` (line/column) to the span-only tree, built in JS as the tape is
	 * decoded, `loc` right after `end`.
	 * @default false
	 */
	locations?: boolean | undefined;
	/** Not accepted here — CSS has no goal, so a set `sourceType` throws. */
	sourceType?: undefined;
	/** Not accepted here, as `sourceType`. */
	dialect?: undefined;
}

/** A source that parsed: its tree. */
export interface ParseSuccess<T> {
	ok: true;
	/** The span-only tree; with `{locations: true}`, `loc` (and Svelte's `name_loc`) added. */
	ast: T;
}

/** A source that did not parse, or nests past tsv's depth limits — `kind` says which. */
export interface ParseFailure {
	ok: false;
	error: TsvParseError | TooDeepError;
}

/**
 * What every `parse_<lang>` returns: it never throws for what it finds in the source (an
 * argument refusal is a thrown `TypeError`, and an engine failure with no point — the 4 GiB
 * size cap, a WASM trap, stack exhaustion — throws too).
 */
export type ParseResult<T> = ParseSuccess<T> | ParseFailure;

/**
 * Parse a Svelte component into its AST — the span-only tree (`start`/`end` offsets);
 * `{locations: true}` adds `loc` / `name_loc`.
 * @throws TypeError when `source` is not a well-formed UTF-16 string, `options` is not an
 *   object, or `options` carries an unknown key, a non-boolean `locations` or a set
 *   `sourceType` or `dialect`
 * @throws Error when the source exceeds the 4 GiB size cap
 */
export declare function parse_svelte(
	source: string,
	options?: SvelteParseOptions
): ParseResult<import('./tsv_ast.js').Root>;

/**
 * Parse TypeScript (or JS) into its ESTree AST — the span-only tree
 * (`start`/`end` offsets); `{locations: true}` adds `loc`.
 * @throws TypeError when `source` is not a well-formed UTF-16 string, `options` is not an
 *   object, or `options` carries an unknown key, a non-boolean `locations`, a
 *   `sourceType` other than `'script'` or `'module'`, or a `dialect` other than `'js'` or
 *   `'ts'`
 * @throws Error when the source exceeds the 4 GiB size cap
 */
export declare function parse_typescript(
	source: string,
	options?: TypeScriptParseOptions
): ParseResult<import('./tsv_ast.js').Program>;

/**
 * Parse CSS into its AST — the span-only tree (`start`/`end` offsets);
 * `{locations: true}` adds `loc`.
 * @throws TypeError when `source` is not a well-formed UTF-16 string, `options` is not an
 *   object, or `options` carries an unknown key, a non-boolean `locations` or a set
 *   `sourceType` or `dialect`
 * @throws Error when the source exceeds the 4 GiB size cap
 */
export declare function parse_css(
	source: string,
	options?: CssParseOptions
): ParseResult<import('./tsv_ast.js').StyleSheetFile>;
