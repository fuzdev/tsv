/**
 * Types for the format API every format-capable tsv npm package exports, and the
 * conventions every options bag of the facade follows (the parse half's declarations are
 * `facade_parse.d.ts`).
 *
 * These declare the PUBLISHED functions — what each package entry re-exports by name
 * from `create_format_api`'s result (`api.js`) — not `api.js`'s own module exports, which
 * are the entries' plumbing and reachable through no package `exports` path. That is why
 * this file is not named `api.d.ts`: a declaration file beside a `.js` of the same
 * basename is read as that module's types, so under a resolver that ignores `exports`
 * (`moduleResolution: node10`) a deep import of `api.js` would type-check as these
 * functions and be `undefined` at runtime. Hand-written; staged into every package that
 * formats.
 *
 * Every option key spells `| undefined` on top of `?`. That is not redundant: under a
 * consumer's `exactOptionalPropertyTypes` a bare `?` accepts an ABSENT key but rejects
 * one explicitly set to `undefined` — and setting it to `undefined` is the documented
 * forwarding idiom (`npm/cli.js` builds `{sourceType: <maybe undefined>}` and hands it
 * to whichever export).
 *
 * The non-TypeScript bags declare `sourceType?: undefined` and `dialect?: undefined` rather
 * than omitting the keys or being `{}`: an empty interface opts out of excess-property and
 * weak-type checking, so it would accept every non-nullish value the runtime refuses; and an
 * omitted key would reject a forwarded `{sourceType: undefined}` the runtime accepts. The
 * TypeScript bags are standalone rather than `extends` of their base, since a settable key is
 * incompatible with the `undefined`-only one.
 *
 * Relative specifiers carry the **`.js`** extension, as in every shipped `.d.ts`: under
 * `moduleResolution: node16`/`nodenext` an extensionless one is TS2834 at the consumer.
 */

import type { TooDeepError, TsvError, TsvParseError } from './facade_error.js';

/**
 * Options accepted by `format_svelte`. Formatting itself is non-configurable, and the parse
 * goal and the dialect are TypeScript's alone, so it carries no settable key. Every unknown key
 * throws, `locations` included: format emits no wire.
 */
export interface SvelteFormatOptions {
	/**
	 * Not accepted here — Svelte's `<script>` is always a module, so a set `sourceType`
	 * throws. Declared (as `undefined`) rather than omitted so one bag still forwards to
	 * whichever formatter.
	 */
	sourceType?: undefined;
	/** Not accepted here — the `lang` attribute names a script's language — so a set one throws. */
	dialect?: undefined;
}

/** Options accepted by `format_css`: none settable, as `SvelteFormatOptions`. */
export interface CssFormatOptions {
	/** Not accepted here — CSS has no goal, so a set `sourceType` throws. */
	sourceType?: undefined;
	/** Not accepted here, as `sourceType`. */
	dialect?: undefined;
}

/** The TypeScript formatter's bag: the same keys, settable. */
export interface TypeScriptFormatOptions {
	/**
	 * Parse goal: at `'script'`, `await` is an ordinary identifier, and
	 * `import`/`export`/`import.meta` and a top-level `for await` are syntax errors. A
	 * script is also **sloppy** unless its own `"use strict"` directive prologue makes it
	 * strict, so `with` and the legacy octal literals/escapes parse there; a module is
	 * always strict.
	 *
	 * Omitted, the source is formatted as a **module, retried as a script** if that
	 * parse fails — so a legacy sloppy script formats without naming a grammar, while
	 * anything the module grammar accepts is never reinterpreted (the printer does not
	 * read the goal, so no output changes). A set value is exact: `'module'` refuses a
	 * script-only source rather than retrying. `parse_typescript` has no such fallback:
	 * omitting the key there means `'module'`.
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

/** A source that formatted: the formatted text. */
export interface FormatSuccess {
	ok: true;
	/** The formatted source — the same string when it was already formatted. */
	code: string;
}

/**
 * A source that did not format, and why. `E` is what the formatter can fail with: every
 * `FormatError` for `format_svelte`, and `TsvParseError | TooDeepError` alone for
 * `format_typescript` and `format_css`, which refuse nothing that parses.
 */
export interface FormatFailure<E extends TsvError = FormatError> {
	ok: false;
	error: E;
}

/**
 * What every `format_<lang>` returns: it never throws for what it finds in the source (an
 * argument refusal is a thrown `TypeError`, and an engine failure with no point — the 4 GiB
 * size cap, a WASM trap, stack exhaustion — throws too). `E` narrows the failure per
 * formatter (`FormatFailure`); the default is any formatter's.
 */
export type FormatResult<E extends TsvError = FormatError> = FormatSuccess | FormatFailure<E>;

/** Why a format failed — `kind` says which. Only `format_svelte` returns a `FormatRefusedError`. */
export type FormatError = TsvParseError | TooDeepError | FormatRefusedError;

/**
 * The source parses, but the formatter cannot print it without changing what it means, so
 * it refuses: a lone CR inside a Svelte in-tag `//` comment, which the format's line-ending
 * normalization would turn into a line break that ends the comment early. Only
 * `format_svelte` refuses.
 */
export interface FormatRefusedError extends TsvError {
	kind: 'refused';
	/** `start + 1`: the span is the refused CR, at which the frame's excerpt ends. */
	end: number;
}

/**
 * Format a Svelte component.
 * @throws TypeError when `source` is not a well-formed UTF-16 string, `options` is not an
 *   object, or `options` carries an unknown key or a set `sourceType` or `dialect`
 * @throws Error when the source exceeds the 4 GiB size cap
 */
export declare function format_svelte(source: string, options?: SvelteFormatOptions): FormatResult;
/**
 * Format TypeScript (or JS).
 * @throws TypeError when `source` is not a well-formed UTF-16 string, `options` is not an
 *   object, or `options` carries an unknown key, a `sourceType` other than `'script'` or
 *   `'module'`, or a `dialect` other than `'js'` or `'ts'`
 * @throws Error when the source exceeds the 4 GiB size cap
 */
export declare function format_typescript(
	source: string,
	options?: TypeScriptFormatOptions
): FormatResult<TsvParseError | TooDeepError>;
/**
 * Format CSS.
 * @throws TypeError when `source` is not a well-formed UTF-16 string, `options` is not an
 *   object, or `options` carries an unknown key or a set `sourceType` or `dialect`
 * @throws Error when the source exceeds the 4 GiB size cap
 */
export declare function format_css(
	source: string,
	options?: CssFormatOptions
): FormatResult<TsvParseError | TooDeepError>;
