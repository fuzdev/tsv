/**
 * Types for the type-strip API the strip-capable tsv npm packages export
 * (`@fuzdev/tsv-wasm`, `@fuzdev/tsv`) — built by `api_strip.js`'s `create_strip_api`.
 * Declares the PUBLISHED function, not `api_strip.js`'s own export; named apart from it
 * for the reason `facade_format.d.ts` gives. It imports only the shared error type every
 * package ships (`facade_error.d.ts`) — no `tsv_ast.d.ts` — so the strip half carries no
 * dependency on the parse half's declarations.
 */

import type { TooDeepError, TsvError, TsvParseError } from './facade_error.js';

/**
 * Options accepted by `strip_typescript`: the parse goal, read as `format_typescript` reads it.
 */
export interface StripOptions {
	/**
	 * Parse goal: at `'script'`, `await` is an ordinary identifier, and
	 * `import`/`export`/`import.meta` and a top-level `for await` are syntax errors. A
	 * script is also **sloppy** unless its own `"use strict"` directive prologue makes it
	 * strict, so `with` and the legacy octal literals/escapes parse there; a module is
	 * always strict. The output is JS at the goal it was read at.
	 *
	 * Omitted, the source is read as a **module, retried as a script** if that parse
	 * fails — so a legacy sloppy script strips without naming a grammar, while anything
	 * the module grammar accepts is never reinterpreted. A set value is exact: `'module'`
	 * refuses a script-only source rather than retrying.
	 */
	sourceType?: 'script' | 'module' | undefined;
}

/** A source that stripped: the JS. */
export interface StripSuccess {
	ok: true;
	/**
	 * The JS: every type-only range blanked to whitespace (one space per UTF-16 unit, each
	 * line terminator inside it kept), plus at most one `;`, `(` or `)` per blanked range
	 * where blanking alone would let ASI or a line break change the parse. Every surviving
	 * character keeps its line and UTF-16 column, so `code.length === source.length`. A
	 * type-free source comes back as the same string.
	 */
	code: string;
}

/** A source that did not strip, and why. */
export interface StripFailure {
	ok: false;
	error: StripError;
}

/** What `strip_typescript` returns: it never throws for what it finds in the source. */
export type StripResult = StripSuccess | StripFailure;

/**
 * Why a strip failed — `kind` says which. A `TsvParseError` is exactly the error
 * `parse_typescript(source, {sourceType})` returns for the goal the error belongs to — the
 * named `sourceType`, or with none named the module's, unless the script retry reached
 * further into the source without stopping at a construct only a module holds (a top-level
 * `import` / `export`, `import.meta`, a top-level `await` or `for await`), which makes it the script's. A
 * `TooDeepError` is the one a parse of the source returns.
 */
export type StripError = TsvParseError | TooDeepError | StripRefusedError;

/**
 * TypeScript that type blanking cannot erase — a construct with runtime semantics, an
 * assertion whose blanking would regroup its expression, or an abstract class where blanking
 * leaves a declaration no JS statement position takes — which the strip refuses rather than
 * transform. The first six are what `erasableSyntaxOnly` rejects.
 */
export type StripRefusedConstruct =
	/** A non-`declare` `enum`, `const enum` included. */
	| 'enum'
	/** A non-`declare` `namespace` holding a value member. */
	| 'value_namespace'
	/** `constructor(public x)` and the other accessibility / `readonly` / `override` modifiers on a constructor parameter. */
	| 'parameter_property'
	/** `import x = require('y')` / `import x = A.B`. */
	| 'import_equals'
	/** `export = x`. */
	| 'export_equals'
	/** An angle-bracket assertion, `<T>x`. */
	| 'type_assertion'
	/** An `as` / `satisfies` whose blanking would regroup the expression around it (`a + b as T / c`, `-a as T ** 2`); parenthesize it to keep it. */
	| 'assertion_grouping'
	/** An `abstract` class as the lone body of an `if` / `else`, a loop or a `with` (`if (a) abstract class C {}`), or as a labelled item (`l: abstract class C {}`), which blanks to a class declaration no JS accepts there; brace the body to keep it. */
	| 'abstract_class_body';

/**
 * The source holds a construct the strip refuses; `start` / `end` / `loc` are its span. The
 * same `kind` as a format's refusal (`FormatRefusedError`): a source that parses, which the
 * operation will not transform.
 */
export interface StripRefusedError extends TsvError {
	kind: 'refused';
	construct: StripRefusedConstruct;
	/** The end of the refused construct: the span covers it whole. */
	end: number;
}

/**
 * Strip the types from TypeScript, keeping every surviving character at its line and
 * UTF-16 column.
 * @throws TypeError when `source` is not a well-formed UTF-16 string, `options` is not an
 *   object, or `options` carries an unknown key or a `sourceType` other than `'script'` or
 *   `'module'`
 * @throws Error when the source exceeds the 4 GiB size cap
 */
export declare function strip_typescript(source: string, options?: StripOptions): StripResult;
