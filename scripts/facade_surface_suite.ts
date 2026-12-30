/**
 * Facade rows every tsv npm package entry is held to, registered by both package suites
 * (`scripts/test_npm.ts` over each WASM variant's auto-init and lazy entries,
 * `scripts/test_napi_npm.ts` over the native loader) so one row cannot drift between them:
 *
 * - every exported function is named for its export — a caller's stack trace and a
 *   `function.name` check read an export's own name, and the facade builds its functions
 *   under computed keys, which name them (an assignment to a computed member leaves it
 *   `''`, which is how the facade's functions once all shipped);
 * - a source holding a lone surrogate is refused by every `format_*` / `parse_*` /
 *   `strip_*` / `parse_imports_*` export, never converted lossily — both engines read the
 *   source as UTF-8, which would replace it with U+FFFD, so the facade refuses one before
 *   either engine sees it (and before the lazy entries' init guard, so the row holds on an
 *   uninitialized one too).
 */

import { describe, it } from 'node:test';
import assert from 'node:assert/strict';

export interface FacadeSurfaceOptions {
	/** The exact count of `format_*` / `parse_*` / `strip_*` exports (`parse_imports_*` among
	 * the `parse_*`) the entry publishes, where the suite knows it; otherwise at least one per
	 * language is required. */
	facade_exports?: number;
}

/**
 * Register the shared facade rows over one package entry, given as its module namespace or
 * as a function returning it for an entry only bound once a test ahead of these has run.
 *
 * @param label - names the entry in the suite's title
 * @param api_or_getter - the entry's exports, or a function returning them
 * @param options - what the caller knows of the entry's export set
 */
export function register_facade_surface_suite(
	label: string,
	api_or_getter: Record<string, any> | (() => Record<string, any>),
	options: FacadeSurfaceOptions = {}
): void {
	const get_api = () => (typeof api_or_getter === 'function' ? api_or_getter() : api_or_getter);
	describe(`facade surface: ${label}`, () => {
		it('every exported function is named for its export', () => {
			const functions = Object.entries(get_api()).filter(
				([, value]) => typeof value === 'function'
			);
			assert.ok(
				functions.length >= 3,
				`expected the published functions, found ${functions.length}`
			);
			for (const [name, value] of functions) {
				assert.equal((value as { name: string }).name, name, name);
			}
		});

		it('a source holding a lone surrogate is refused, never converted lossily', () => {
			const api = get_api();
			const exports = Object.keys(api).filter((name) => /^(format|parse|strip)_/.test(name));
			if (options.facade_exports === undefined) {
				assert.ok(exports.length >= 3, `expected the facade's exports, found ${exports.length}`);
			} else {
				assert.equal(exports.length, options.facade_exports);
			}
			for (const name of exports) {
				// the imports family's noun is its own, not the `parse_` prefix it shares
				const noun = name.startsWith('parse_imports_') ? 'imports' : name.split('_')[0];
				assert.throws(() => api[name]('"\uD800";'), {
					name: 'TypeError',
					message: `${noun} source must be well-formed UTF-16 (a lone surrogate at offset 1)`
				});
			}
		});
	});
}

/** One call to `f` with two comparisons in JS, and with one generic call in TypeScript. */
const TWO_READINGS = 'f(a < (x | y), c > (d));\n';

/** Two comparisons in JS, and a syntax error in TypeScript, whose type arguments nothing follows. */
const JS_ONLY = "import 'a';\nf(a < b, c >\n d);\n";

/**
 * Assert the TypeScript `dialect` option reaches the engine through every export of `api` that
 * takes it: `'js'` and `'ts'` read the two sources above apart, and an unset one is `'ts'`.
 *
 * @param api - an initialized entry's exports, or two entries' merged
 */
export function assert_dialect_axis(api: Record<string, any>): void {
	if (api.format_typescript) {
		const code = (options?: unknown) => api.format_typescript(TWO_READINGS, options).code;
		assert.equal(code({ dialect: 'js' }), 'f(a < (x | y), c > d);\n');
		assert.equal(code({ dialect: 'ts' }), 'f(a<x | y, c>(d));\n');
		assert.equal(code(), code({ dialect: 'ts' }));
		assert.equal(api.format_typescript(JS_ONLY, { dialect: 'js' }).ok, true);
		assert.equal(api.format_typescript(JS_ONLY).ok, false);
		// a script the module grammar refuses is retried in the dialect the bag names
		const script = `with (o) {\n\t${TWO_READINGS}}\n`;
		assert.match(api.format_typescript(script, { dialect: 'js' }).code, /c > d/);
	}
	if (api.parse_typescript) {
		const args = (options?: unknown) =>
			api
				.parse_typescript(TWO_READINGS, options)
				.ast.body[0].expression.arguments.map((node: { type: string }) => node.type);
		assert.deepEqual(args({ dialect: 'js' }), ['BinaryExpression', 'BinaryExpression']);
		assert.deepEqual(args({ dialect: 'ts' }), ['CallExpression']);
		assert.deepEqual(args(), ['CallExpression']);
		assert.deepEqual(args({ dialect: 'js', locations: true }), args({ dialect: 'js' }));
		// the wire does not name the dialect
		assert.equal('dialect' in api.parse_typescript('x;', { dialect: 'js' }).ast, false);
	}
	if (api.parse_imports_typescript) {
		assert.equal(api.parse_imports_typescript(JS_ONLY, { dialect: 'js' }).records.length, 1);
		assert.equal(api.parse_imports_typescript(JS_ONLY).ok, false);
	}
}
