/**
 * Regression test for the canonical (prettier) baseline's `filepath`/parser handling.
 *
 * The corpus comparison's prettier baseline MUST format with a `filepath` hint so
 * prettier applies the same extension-specific heuristics a real on-disk file
 * gets (and that `tsv_debug`'s sidecar already applies). Without it, prettier
 * can't tell `.ts` from `.tsx` and force-adds the JSX-disambiguating trailing
 * comma to single-type-param arrows (`<T,>`) — a comma a real `.ts` run never
 * emits, which once manufactured ~39 phantom corpus divergences against `.ts`
 * code tsv was formatting correctly. See `canonical.ts` and prettier's
 * `shouldForceTrailingComma` in `src/language-js/print/type-parameters.js`.
 *
 * The second axis these tests pin is the `.js` / `.mjs` / `.cjs` → **babel** vs `.ts` →
 * **typescript** parser routing: the corpus collapses both into one `typescript`
 * Language, but real prettier-on-`.js` uses babel (preserves JSDoc `@type` casts)
 * while prettier-on-`.ts` uses typescript (strips them). tsv preserves casts
 * uniformly, so without the `.js` routing every `.js` file with a cast read as a
 * phantom `jsdoc_type_cast_parens` divergence. See `canonical.format_async`. The parse side
 * splits by the same paths, plain acorn against acorn-typescript (`canonical.parse`).
 */

import { deepStrictEqual as assertEquals, ok as assert, throws as assertThrows } from 'node:assert';
import { test } from 'vitest';
import { CanonicalImplementation } from './canonical.ts';
import { load_all_versions } from './versions.ts';

async function make_canonical(): Promise<CanonicalImplementation> {
	const impl = new CanonicalImplementation((await load_all_versions()).canonical);
	await impl.init();
	return impl;
}

test('canonical: single-type-param arrow keeps `<T>` (no comma) in pure .ts', async () => {
	const impl = await make_canonical();
	try {
		const out = await impl.format_async('const f = <T>(x: T) => x;\n', 'typescript');
		assertEquals(out, 'const f = <T>(x: T) => x;\n');
		assert(!out.includes('<T,>'), `expected no JSX-disambiguating comma in .ts, got: ${out}`);
	} finally {
		impl.dispose();
	}
});

test('canonical: an existing `<T,>` is normalized to `<T>` in pure .ts', async () => {
	const impl = await make_canonical();
	try {
		// Filepath-aware prettier strips the comma for `.ts`; a missing filepath would keep it.
		const out = await impl.format_async('const f = <T,>(x: T) => x;\n', 'typescript');
		assertEquals(out, 'const f = <T>(x: T) => x;\n');
	} finally {
		impl.dispose();
	}
});

test('canonical: `.js` path routes through babel and preserves a JSDoc `@type` cast', async () => {
	const impl = await make_canonical();
	try {
		// babel (real prettier-on-`.js`) keeps the cast parens; tsv preserves them too, so
		// passing the real `.js` path makes the oracle match tsv instead of a phantom divergence.
		for (const path of ['foo.js', 'foo.mjs', 'foo.cjs', 'FOO.JS']) {
			const out = await impl.format_async(
				'const x = /** @type {string} */ (y);\n',
				'typescript',
				path
			);
			assertEquals(out, 'const x = /** @type {string} */ (y);\n', path);
		}
	} finally {
		impl.dispose();
	}
});

test('canonical: `.ts` path routes through typescript and strips a JSDoc `@type` cast', async () => {
	const impl = await make_canonical();
	try {
		// typescript (real prettier-on-`.ts`) drops the cast parens — the sanctioned
		// `jsdoc_type_cast_ts_prettier_divergence` direction. Pins that `.ts` still routes here
		// (not babel) so the routing split is real, not an accidental babel-everywhere.
		const out = await impl.format_async(
			'const x = /** @type {string} */ (y);\n',
			'typescript',
			'foo.ts'
		);
		assertEquals(out, 'const x = /** @type {string} */ y;\n');
	} finally {
		impl.dispose();
	}
});

test('canonical: a JS path parses with acorn, and with acorn-typescript where acorn refuses', async () => {
	const impl = await make_canonical();
	/** The type of the first argument of the call `source` is. */
	const first_argument = (source: string, path?: string, goal?: 'module' | 'script'): string => {
		// deno-lint-ignore no-explicit-any
		const program = impl.parse(source, 'typescript', goal, path) as any;
		return program.body[0].expression.arguments[0].type;
	};
	try {
		// two comparisons in JS, one generic call in TypeScript
		for (const goal of [undefined, 'module', 'script'] as const) {
			for (const path of ['foo.js', 'foo.mjs', 'foo.cjs', 'foo.svelte.js']) {
				assertEquals(first_argument('f(a < b, c > (d));', path, goal), 'BinaryExpression', path);
			}
			for (const path of ['foo.ts', 'foo.svelte.ts', undefined]) {
				assertEquals(first_argument('f(a < b, c > (d));', path, goal), 'CallExpression', path);
			}
		}
		// an annotation, which acorn refuses
		assertEquals(first_argument('f((a: T) => a);', 'foo.js'), 'ArrowFunctionExpression');
		// the script goal reaches acorn
		assertEquals(
			first_argument('f(a < b, c > (d), await);', 'foo.js', 'script'),
			'BinaryExpression'
		);
		assertThrows(() => impl.parse('f(a <', 'typescript', undefined, 'foo.js'));
	} finally {
		impl.dispose();
	}
});

test('canonical: single-type-param arrow keeps `<T,>` in .svelte (JSX disambiguation)', async () => {
	const impl = await make_canonical();
	try {
		// In a Svelte `<script lang="ts">`, prettier force-adds the JSX-disambiguating
		// comma (no `.ts` filepath, so its `shouldForceTrailingComma` guard fires). This
		// pins that canonical baseline behavior — the corpus comparison depends on it. tsv
		// itself diverges here, emitting the bare `<T>` (it has no JSX, and Svelte's parser
		// accepts the bare form); see the single_type_param_prettier_divergence fixture and
		// docs/conformance_prettier_ts.md §TypeScript.
		const out = await impl.format_async(
			'<script lang="ts">\n\tconst f = <T>(x: T) => x;\n</script>\n',
			'svelte'
		);
		assert(out.includes('<T,>'), `expected disambiguating comma in .svelte, got: ${out}`);
	} finally {
		impl.dispose();
	}
});
