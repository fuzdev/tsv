/**
 * The npm packages' facade (`crates/tsv_wasm/npm/api.js` + `api_parse.js`) over a FAKE
 * engine: the options reader every package shares, its refusals word for word, the
 * source-type and `locations` forwarding, and the result every export returns
 * (the failure an engine returns, handed back as it is once checked; what it throws, passed
 * through).
 *
 * A fake engine rather than a built package on purpose: what this grades is the
 * facade's own logic, which needs no artifact — so it gates in `npm run check`
 * (`test:node`) on a bare clone. The package suites (`scripts/test_npm.ts`,
 * `scripts/test_napi_npm.ts`) grade the same surface through the real engines (the tape
 * decoder's loc mode included, whose `npm run check:tape` leg grades it against the Rust
 * emitter), and `npm run check:loc` grades the reconstruction itself against that emitter.
 */

import { deepStrictEqual, notStrictEqual, strictEqual, throws } from 'node:assert';
import { runInNewContext } from 'node:vm';
import { test } from 'vitest';

import { create_format_api, read_options } from '../crates/tsv_wasm/npm/api.js';
import { create_parse_api } from '../crates/tsv_wasm/npm/api_parse.js';
import { create_locator, reconstruct_locations } from '../crates/tsv_wasm/npm/locations.js';

type Call = {
	source: string;
	source_type: string | undefined;
	dialect: string | undefined;
	locations?: boolean;
};

/** A node literal handed to the reconstruction, which stamps its `loc` in place. */
type LocatedNode = {
	type: string;
	start: number;
	end: number;
	loc?: { end: { line: number; column: number } };
	[key: string]: unknown;
};

/** A span-only wire for `source`: a root spanning it, as every engine emits. */
const span_wire = (type: string, source: string): string =>
	JSON.stringify({ type, start: 0, end: source.length, body: [] });

/** A fake engine over all three languages that records every call it gets. */
function fake_engine() {
	const calls: Array<Call & { op: string; language: string }> = [];
	const roots: Record<string, string> = {
		svelte: 'Root',
		typescript: 'Program',
		css: 'StyleSheetFile'
	};
	const family = <T>(op: string, f: (language: string, source: string, locations?: boolean) => T) =>
		Object.fromEntries(
			Object.keys(roots).map((language) => [
				language,
				(source: string, source_type?: string, dialect?: string, locations?: boolean) => {
					calls.push(
						locations === undefined
							? { op, language, source, source_type, dialect }
							: { op, language, source, source_type, dialect, locations }
					);
					return f(language, source, locations);
				}
			])
		);
	return {
		calls,
		engine: {
			// the engine builds `loc` itself when asked, as the tape route's decoder does
			parse: family('parse', (language, source, locations) => {
				const ast = JSON.parse(span_wire(roots[language]!, source));
				if (locations === true) reconstruct_locations(source, ast, { language: language as 'css' });
				return { ok: true, ast };
			}),
			format: family('format', (_language, source) => `formatted:${source}`)
		}
	};
}

/** Assert `f` throws a `TypeError` — the class of every argument refusal — whose message is
 * exactly `message`. */
const throws_type_error = (f: () => unknown, message: string): void => {
	throws(f, (e: unknown) => e instanceof TypeError && e.message === message);
};

/** Assert `f` throws a `RangeError` whose message matches `pattern`. */
const throws_range_error = (f: () => unknown, pattern: RegExp): void => {
	throws(f, (e: unknown) => e instanceof RangeError && pattern.test(e.message));
};

test('read_options: defaults — locations off, the source type and the dialect unset', () => {
	for (const options of [undefined, null, {}]) {
		deepStrictEqual(read_options(options, 'parse', 'typescript'), {
			locations: false,
			source_type: undefined,
			dialect: undefined
		});
	}
	// a supported key set to `undefined` is its default, sourceType included on a
	// language that refuses a set one — the forwarding idiom
	for (const kind of ['parse', 'format'] as const) {
		deepStrictEqual(read_options({ sourceType: undefined }, kind, 'svelte'), {
			locations: false,
			source_type: undefined,
			dialect: undefined
		});
	}
	deepStrictEqual(read_options({ locations: undefined, sourceType: undefined }, 'parse', 'css'), {
		locations: false,
		source_type: undefined,
		dialect: undefined
	});
	deepStrictEqual(read_options({ locations: true, sourceType: 'script' }, 'parse', 'typescript'), {
		locations: true,
		source_type: 'script',
		dialect: undefined
	});
	deepStrictEqual(read_options({ sourceType: 'module' }, 'parse', 'typescript'), {
		locations: false,
		source_type: 'module',
		dialect: undefined
	});
	deepStrictEqual(read_options({ sourceType: 'script' }, 'format', 'typescript'), {
		locations: false,
		source_type: 'script',
		dialect: undefined
	});
	// the dialect beside it: a key of every export but the strip
	for (const kind of ['parse', 'format', 'imports'] as const) {
		for (const dialect of ['js', 'ts', undefined]) {
			deepStrictEqual(read_options({ dialect }, kind, 'typescript'), {
				locations: false,
				source_type: undefined,
				dialect
			});
		}
		deepStrictEqual(read_options({ dialect: undefined }, kind, 'svelte'), {
			locations: false,
			source_type: undefined,
			dialect: undefined
		});
	}
});

test('read_options: every refusal, word for word', () => {
	throws_type_error(
		() => read_options('script', 'parse', 'typescript'),
		'parse options must be an object'
	);
	throws_type_error(
		() => read_options(['script'], 'format', 'typescript'),
		'format options must be an object'
	);
	throws_type_error(
		() => read_options({ locations: 'yes' }, 'parse', 'typescript'),
		"parse option 'locations' must be a boolean (got 'yes')"
	);
	throws_type_error(
		() => read_options({ locations: null }, 'parse', 'svelte'),
		"parse option 'locations' must be a boolean (got null)"
	);
	throws_type_error(
		() => read_options({ sourceType: 'module' }, 'parse', 'svelte'),
		"parse option 'sourceType' is only supported for TypeScript"
	);
	// one text for every value that is not a goal, the value described
	for (const [value, got] of [
		[true, 'true'],
		['sloppy', "'sloppy'"],
		['', "''"],
		[null, 'null'],
		[1, '1'],
		[{}, 'object']
	] as const) {
		throws_type_error(
			() => read_options({ sourceType: value }, 'format', 'typescript'),
			`format option 'sourceType' must be 'script' or 'module' (got ${got})`
		);
	}
	throws_type_error(
		() => read_options({ sourceType: 'sloppy' }, 'parse', 'typescript'),
		"parse option 'sourceType' must be 'script' or 'module' (got 'sloppy')"
	);
	// the dialect's, in the same words
	for (const [value, got] of [
		['JS', "'JS'"],
		['', "''"],
		[null, 'null'],
		[1, '1']
	] as const) {
		throws_type_error(
			() => read_options({ dialect: value }, 'format', 'typescript'),
			`format option 'dialect' must be 'js' or 'ts' (got ${got})`
		);
	}
	for (const [kind, language] of [
		['parse', 'svelte'],
		['format', 'css'],
		['imports', 'svelte']
	] as const) {
		throws_type_error(
			() => read_options({ dialect: 'ts' }, kind, language),
			`${kind} option 'dialect' is only supported for TypeScript`
		);
	}
	// the strip takes none, whatever its value
	for (const dialect of ['js', 'ts', undefined]) {
		throws_type_error(
			() => read_options({ dialect }, 'strip', 'typescript'),
			"unknown strip option 'dialect' (expected 'sourceType')"
		);
	}
	// a refused string is echoed escaped — no raw line break, control character, bidi
	// control or lone surrogate reaches the message, and a quote cannot close the literal
	// early — and clipped past 40 UTF-16 units, the `…` inside the quotes, never splitting
	// a surrogate pair. `locations.js` restates the rule, so both copies run the table.
	for (const [value, got] of [
		['a\nb', String.raw`'a\nb'`],
		[`it's "x"`, String.raw`'it\'s "x"'`],
		['\u0000\\', String.raw`'\u0000\\'`],
		['\uD800', String.raw`'\ud800'`],
		['a\u2028b\u2029', String.raw`'a\u2028b\u2029'`],
		['\u0085\u009b[1m\u007f', String.raw`'\u0085\u009b[1m\u007f'`],
		['\u202ex\u2066', String.raw`'\u202ex\u2066'`],
		['\u200e\u200f\u202a\u2069\u061c', String.raw`'\u200e\u200f\u202a\u2069\u061c'`],
		['x'.repeat(40), `'${'x'.repeat(40)}'`],
		['x'.repeat(41), `'${'x'.repeat(40)}…'`],
		['x'.repeat(39) + '\u{1F600}', `'${'x'.repeat(39)}…'`],
		['y\n'.repeat(1000), `'${String.raw`y\n`.repeat(20)}…'`]
	]) {
		throws_type_error(
			() => read_options({ sourceType: value }, 'format', 'typescript'),
			`format option 'sourceType' must be 'script' or 'module' (got ${got})`
		);
		throws_type_error(
			() => create_locator('a', { language: value as 'css' }),
			`locations option 'language' must be 'typescript', 'svelte' or 'css' (got ${got})`
		);
	}
	// an unknown key errors whatever its value, `undefined` included; the detail names the
	// export's own key set
	throws_type_error(
		() => read_options({ locatons: undefined }, 'parse', 'typescript'),
		"unknown parse option 'locatons' (expected 'locations', 'sourceType' or 'dialect')"
	);
	throws_type_error(
		() => read_options({ x: 1 }, 'parse', 'svelte'),
		"unknown parse option 'x' (expected 'locations')"
	);
	throws_type_error(
		() => read_options({ x: 1 }, 'strip', 'typescript'),
		"unknown strip option 'x' (expected 'sourceType')"
	);
	// an unknown key is quoted by the same rule as a refused value, in both copies
	throws_type_error(
		() => read_options({ 'k\u202e\n': 1 }, 'parse', 'svelte'),
		String.raw`unknown parse option 'k\u202e\n' (expected 'locations')`
	);
	throws_type_error(
		() => create_locator('a', { 'k\u202e\n': 1 } as never),
		String.raw`unknown locations option 'k\u202e\n' (expected 'language')`
	);
	throws_type_error(
		() => read_options({ locations: false }, 'format', 'typescript'),
		"unknown format option 'locations' (expected 'sourceType' or 'dialect')"
	);
	throws_type_error(
		() => read_options({ anything: true }, 'format', 'css'),
		"unknown format option 'anything' (this export takes no options)"
	);
	throws_type_error(
		() => read_options({ locations: undefined }, 'strip', 'typescript'),
		"unknown strip option 'locations' (expected 'sourceType')"
	);
});

test('read_options: a throwing getter is named, its error kept as the cause', () => {
	const getter_error = new Error('getter exploded');
	const bag = (name: string) =>
		Object.defineProperty({}, name, {
			enumerable: true,
			get() {
				throw getter_error;
			}
		});
	for (const [name, noun] of [
		['locations', 'parse'],
		['sourceType', 'format'],
		['dialect', 'imports']
	] as const) {
		throws(
			() => read_options(bag(name), noun, 'typescript'),
			(e: unknown) =>
				e instanceof TypeError &&
				e.message === `failed to read ${noun} option '${name}'` &&
				e.cause === getter_error
		);
	}
	// an unknown key is refused before it is read, so its getter never runs
	throws_type_error(
		() => read_options(bag('locatons'), 'parse', 'typescript'),
		"unknown parse option 'locatons' (expected 'locations', 'sourceType' or 'dialect')"
	);
});

test('read_options: a non-plain object reads as a keyless bag — all defaults', () => {
	for (const options of [new Date(0), new Map([['locations', true]])]) {
		deepStrictEqual(read_options(options, 'parse', 'typescript'), {
			locations: false,
			source_type: undefined,
			dialect: undefined
		});
	}
});

test("parse: the span tree by default, the engine's `loc` tree on request", () => {
	const { engine, calls } = fake_engine();
	const api = create_parse_api(engine);
	const source = 'let x = 1;\nx;';
	const ast = api.parse_typescript(source);
	deepStrictEqual(ast, { ok: true, ast: JSON.parse(span_wire('Program', source)) });
	strictEqual(calls.at(-1)?.op, 'parse');
	strictEqual(calls.at(-1)?.locations, false);
	const located = api.parse_typescript(source, { locations: true }).ast;
	strictEqual(calls.at(-1)?.locations, true);
	deepStrictEqual(located.loc, { start: { line: 1, column: 0 }, end: { line: 2, column: 2 } });
});

test("parse: `locations` reaches every language's engine, a boolean either way", () => {
	const { engine, calls } = fake_engine();
	const api = create_parse_api(engine);
	for (const language of ['svelte', 'typescript', 'css'] as const) {
		api[`parse_${language}`]('a', { locations: true });
		deepStrictEqual(calls.at(-1), {
			op: 'parse',
			language,
			source: 'a',
			source_type: undefined,
			dialect: undefined,
			locations: true
		});
		api[`parse_${language}`]('a', { locations: undefined });
		strictEqual(calls.at(-1)?.locations, false);
	}
});

test('reconstruct_locations: the language is inferred from a root, never guessed', () => {
	// each parse root names its document
	const lf_cr = 'a\rb';
	for (const [type, line] of [
		['Root', 1],
		['Program', 2],
		['StyleSheetFile', 1]
	] as const) {
		const tree = JSON.parse(span_wire(type, lf_cr));
		const ast = reconstruct_locations(lf_cr, tree);
		strictEqual(ast, tree, 'mutated in place and returned');
		strictEqual(ast.loc.end.line, line, type);
	}
	// a subtree names no document: refused, rather than read under TypeScript's rule
	const fragment: LocatedNode = { type: 'Fragment', start: 0, end: 3, nodes: [] };
	throws_type_error(
		() => reconstruct_locations(lf_cr, fragment),
		"locations option 'language' is required: cannot infer the document's language from " +
			"a 'Fragment' root — pass {language: 'typescript' | 'svelte' | 'css'}, or the " +
			"parse's own root (Root, Program or StyleSheetFile)"
	);
	throws_type_error(
		() => reconstruct_locations(lf_cr, { start: 0, end: 3 }),
		"locations option 'language' is required: cannot infer the document's language from " +
			"a root with no type — pass {language: 'typescript' | 'svelte' | 'css'}, or the " +
			"parse's own root (Root, Program or StyleSheetFile)"
	);
	// a Svelte `<script>`'s program is a `Program` that starts after its tag: refused,
	// rather than read as a TypeScript root (ECMAScript terminators, a counted BOM)
	const svelte_source = '<script>\na\rb\n</script>';
	const script_program: LocatedNode = {
		type: 'Program',
		start: 8,
		end: 13,
		body: [],
		sourceType: 'module'
	};
	throws_type_error(
		() => reconstruct_locations(svelte_source, script_program),
		"locations option 'language' is required: cannot infer the document's language from " +
			"a 'Program' that does not span the source — pass {language: 'typescript' | " +
			"'svelte' | 'css'}, or the parse's own root (Root, Program or StyleSheetFile)"
	);
	strictEqual(
		reconstruct_locations(svelte_source, script_program, { language: 'svelte' }).loc!.end.line,
		3
	);
	// named, a subtree reconstructs under that language's rule
	strictEqual(reconstruct_locations(lf_cr, fragment, { language: 'svelte' }).loc!.end.line, 1);
	// a named language that is not one of the three keeps the locator's own refusal
	throws_type_error(
		() => reconstruct_locations(lf_cr, fragment, { language: 'html' as 'css' }),
		"locations option 'language' must be 'typescript', 'svelte' or 'css' (got 'html')"
	);
});

test('locations: a non-string source is refused, as read_source refuses one', () => {
	const ast = JSON.parse(span_wire('Program', 'x'));
	for (const [source, got] of [
		[42, 'number'],
		[null, 'null'],
		[undefined, 'undefined'],
		[{}, 'object']
	] as const) {
		const message = `locations source must be a string (got ${got})`;
		const bad = source as unknown as string;
		throws_type_error(() => create_locator(bad, { language: 'typescript' }), message);
		throws_type_error(() => reconstruct_locations(bad, ast), message);
	}
	// the source comes first: a call in the other order is refused, never read as a tree
	throws_type_error(
		() => reconstruct_locations(ast as unknown as string, 'x'),
		'locations source must be a string (got object)'
	);
});

// The line table has two builders — an `indexOf('\n')` walk when LF is the only terminator in
// play (every Svelte and CSS document, and a TypeScript one with no CR, U+2028 or U+2029),
// and a per-unit scan otherwise. Both are graded here against one reference over every
// offset of seeded random documents drawn from the terminator alphabet, in each language,
// so a document routed to either builder answers as the per-unit rule says.
test('create_locator: both line-table builders answer as the per-unit rule', () => {
	/** The reference: every offset's `{line, column}` by one per-unit pass. */
	const reference = (text: string, ecmascript: boolean) => {
		const points = [];
		let line = 1;
		let line_start = 0;
		for (let i = 0; i <= text.length; i++) {
			points.push({ line, column: i - line_start });
			const c = text[i];
			const breaks =
				c === '\n' ||
				(ecmascript && c === '\r' && text[i + 1] !== '\n') ||
				(ecmascript && (c === '\u2028' || c === '\u2029'));
			if (breaks) {
				line++;
				line_start = i + 1;
			}
		}
		return points;
	};
	const alphabet = ['a', '\n', '\r', '\r\n', '\u2028', '\u2029', '\u0085', '😀'];
	let seed = 0x9e3779b9;
	/** A seeded xorshift32 draw in `[0, n)`, so a failure reproduces. */
	const draw = (n: number) => {
		seed ^= seed << 13;
		seed ^= seed >>> 17;
		seed ^= seed << 5;
		return (seed >>> 0) % n;
	};
	for (let k = 0; k < 2000; k++) {
		let text = '';
		for (let n = draw(12); n > 0; n--) text += alphabet[draw(alphabet.length)];
		// every third document LF-only, so the TypeScript fast path is drawn too
		if (k % 3 === 0) text = text.replace(/[\r\u2028\u2029]/g, 'b');
		for (const language of ['typescript', 'svelte', 'css'] as const) {
			const locator = create_locator(text, { language });
			const expected = reference(text, language === 'typescript');
			for (let offset = 0; offset <= text.length; offset++) {
				deepStrictEqual(
					locator.position_at(offset),
					expected[offset],
					`${language} ${JSON.stringify(text)} at ${offset}`
				);
			}
		}
	}
});

test("create_locator: position_at answers one offset in the wire's coordinates", () => {
	const ts = create_locator('ab\r\ncd', { language: 'typescript' });
	deepStrictEqual(ts.position_at(0), { line: 1, column: 0 });
	deepStrictEqual(ts.position_at(4), { line: 2, column: 0 });
	// the end of the text is a position
	deepStrictEqual(ts.position_at(6), { line: 2, column: 2 });
	// a Svelte or CSS document indexes the text without its BOM, so its length is one less
	const css = create_locator('\uFEFFa\nb', { language: 'css' });
	deepStrictEqual(css.position_at(2), { line: 2, column: 0 });
	deepStrictEqual(css.position_at(3), { line: 2, column: 1 });
	throws_range_error(() => css.position_at(4), /from 0 to 3.*\(got 4\)/);
	// a number that is not a position of the text is out of range
	for (const [offset, got] of [
		[-1, '-1'],
		[1.5, '1.5'],
		[Number.NaN, 'NaN'],
		[Infinity, 'Infinity'],
		[7, '7']
	] as const) {
		throws_range_error(
			() => ts.position_at(offset),
			new RegExp(`^position_at: offset must be an integer from 0 to 6, .*\\(got ${got}\\)$`)
		);
	}
	// a value that is not a number is the wrong type, as every argument refusal is
	for (const [offset, got] of [
		['1', "'1'"],
		[undefined, 'none'],
		[null, 'null'],
		[1n, 'bigint'],
		[{ valueOf: () => 1 }, 'object']
	] as const) {
		throws_type_error(
			() => ts.position_at(offset as unknown as number),
			`position_at: offset must be a number (got ${got})`
		);
	}
});

test("a locator's loc_of: null without a span, a RangeError for one the text does not hold", () => {
	const source = 'a\nbc';
	const locator = create_locator(source, { language: 'svelte' });
	deepStrictEqual(locator.loc_of({ start: 2, end: 4 }), {
		start: { line: 2, column: 0 },
		end: { line: 2, column: 2 }
	});
	for (const node of [null, undefined, {}, { start: 0 }, { start: '0', end: 1 }]) {
		strictEqual(locator.loc_of(node as never), null);
	}
	for (const [start, end] of [
		[0, 5],
		[5, 5],
		[3, 2],
		[-1, 2],
		[0.5, 2]
	]) {
		const pattern = new RegExp(`^loc_of: node span ${start}\\.\\.${end} is not a range`);
		throws_range_error(() => locator.loc_of({ start, end }), pattern);
	}
	// the bound is the INDEXED text's: a Svelte BOM is not in the wire's coordinates
	const bom_locator = create_locator('\uFEFFa\nbc', { language: 'svelte' });
	deepStrictEqual(bom_locator.loc_of({ start: 2, end: 4 }), {
		start: { line: 2, column: 0 },
		end: { line: 2, column: 2 }
	});
	throws_range_error(() => bom_locator.loc_of({ start: 2, end: 5 }), /^loc_of: node span 2\.\.5/);
	// a `-0` offset is offset 0, not a `column: -0`
	deepStrictEqual(locator.position_at(-0), { line: 1, column: 0 });
	deepStrictEqual(locator.loc_of({ start: -0, end: -0 }), {
		start: { line: 1, column: 0 },
		end: { line: 1, column: 0 }
	});
});

test("a locator's loc_of names a throwing getter and reads each offset once", () => {
	const locator = create_locator('a\nbc', { language: 'svelte' });
	const cause = new Error('boom');
	for (const key of ['start', 'end'] as const) {
		const node = { start: 0, end: 1 };
		Object.defineProperty(node, key, {
			get() {
				throw cause;
			}
		});
		throws(
			() => locator.loc_of(node),
			(e: unknown) =>
				e instanceof TypeError &&
				e.message === `loc_of: failed to read the node's '${key}'` &&
				e.cause === cause
		);
	}
	// a getter answering a number once and a string after is read once, as the number
	const reads = { start: 0, end: 0 };
	const node = {
		get start() {
			return reads.start++ === 0 ? 2 : 'x';
		},
		get end() {
			return reads.end++ === 0 ? 4 : 'x';
		}
	};
	deepStrictEqual(locator.loc_of(node as never), {
		start: { line: 2, column: 0 },
		end: { line: 2, column: 2 }
	});
	deepStrictEqual(reads, { start: 1, end: 1 });
});

test('locations: the options bag is read as the facade reads one', () => {
	const ast: LocatedNode = { type: 'Program', start: 0, end: 1 };
	for (const bag of ['typescript', 1, ['typescript']]) {
		throws_type_error(
			() => create_locator('a', bag as never),
			'locations options must be an object'
		);
		throws_type_error(
			() => reconstruct_locations('a', ast, bag as never),
			'locations options must be an object'
		);
	}
	throws_type_error(
		() => create_locator('a', { langauge: 'css' } as never),
		"unknown locations option 'langauge' (expected 'language')"
	);
	const getter_error = new Error('getter exploded');
	throws(
		() =>
			create_locator('a', {
				get language(): never {
					throw getter_error;
				}
			}),
		(e: unknown) =>
			e instanceof TypeError &&
			e.message === "failed to read locations option 'language'" &&
			e.cause === getter_error
	);
	// a set `language` is never inferred around, `null` included
	throws_type_error(
		() => reconstruct_locations('a', ast, { language: null } as never),
		"locations option 'language' must be 'typescript', 'svelte' or 'css' (got null)"
	);
	// `create_locator` takes no inference: the language is required, the value described
	for (const [bag, got] of [
		[undefined, 'none'],
		[{}, 'none'],
		[{ language: 'js' }, "'js'"],
		[{ language: 1 }, '1']
	] as const) {
		throws_type_error(
			() => create_locator('a', bag as never),
			`locations option 'language' must be 'typescript', 'svelte' or 'css' (got ${got})`
		);
	}
	// unset — an absent bag, `null`, or the key set to `undefined` — infers
	for (const bag of [undefined, null, {}, { language: undefined }]) {
		strictEqual(reconstruct_locations('a', { ...ast }, bag as never).loc!.end.column, 1);
	}
	// the bag is read by its own enumerable keys alone, as `read_options` reads one: an
	// inherited `language` is not a setting
	const inherited = Object.create({ language: 'css' });
	throws_type_error(
		() => create_locator('a', inherited),
		"locations option 'language' must be 'typescript', 'svelte' or 'css' (got none)"
	);
	// so the language is inferred from the `Program` root (TypeScript's rule: the lone CR
	// breaks a line), not read off the prototype (CSS's: it does not)
	const program: LocatedNode = { type: 'Program', start: 0, end: 3 };
	strictEqual(reconstruct_locations('a\rb', program, inherited).loc!.end.line, 2);
});

test('reconstruct_locations: depth costs no JS stack', () => {
	// far past where a frame-per-level walk throws a `RangeError` on every runtime; each
	// level nests an array too, which a recursive walk pays a frame for as well
	const depth = 100_000;
	let element: Record<string, unknown> = { type: 'Text', start: 0, end: 1, raw: 'x', data: 'x' };
	const innermost = element;
	for (let i = 0; i < depth; i++) {
		element = {
			type: 'RegularElement',
			start: 0,
			end: 1,
			name: 'div',
			attributes: [],
			fragment: { type: 'Fragment', nodes: [[element]] }
		};
	}
	const root = { type: 'Root', start: 0, end: 1, fragment: { type: 'Fragment', nodes: [element] } };
	reconstruct_locations('x', root);
	deepStrictEqual(innermost.loc, { start: { line: 1, column: 0 }, end: { line: 1, column: 1 } });
});

test('reconstruct_locations: an in-tag comment is told by where it sits in the tree', () => {
	// Svelte's template reader collects a comment written between an element's attributes
	// (it gets `character`); acorn collects the rest (the plain shape) — one inside an
	// attribute value, or inside a `<svelte:element>`'s `this={…}`, whose `tag` span
	// excludes the braces. All three are written in the one comment key order.
	const source =
		'<div /* a */ title={/* b */ x}></div><svelte:element this={/* c */ y}></svelte:element>';
	const at = (needle: string) => source.indexOf(needle);
	const comment = (text: string): Record<string, unknown> => ({
		type: 'Block',
		value: ` ${text} `,
		start: at(`/* ${text}`),
		end: at(`/* ${text}`) + 7
	});
	const [a, b, c] = [comment('a'), comment('b'), comment('c')];
	const div_end = at('<svelte:element');
	const div = {
		type: 'RegularElement',
		start: 0,
		end: div_end,
		name: 'div',
		attributes: [
			{
				type: 'Attribute',
				start: at('title'),
				end: at(' x}') + 3,
				name: 'title',
				value: {
					type: 'ExpressionTag',
					start: at('{/* b'),
					end: at(' x}') + 3,
					expression: { type: 'Identifier', start: at(' x}') + 1, end: at(' x}') + 2, name: 'x' }
				}
			}
		],
		fragment: { type: 'Fragment', nodes: [] }
	};
	const element = {
		type: 'SvelteElement',
		start: div_end,
		end: source.length,
		name: 'svelte:element',
		tag: { type: 'Identifier', start: at(' y}') + 1, end: at(' y}') + 2, name: 'y' },
		attributes: [],
		fragment: { type: 'Fragment', nodes: [] }
	};
	const root = {
		type: 'Root',
		start: 0,
		end: source.length,
		fragment: { type: 'Fragment', nodes: [div, element] },
		comments: [a, b, c]
	};
	reconstruct_locations(source, root);
	deepStrictEqual(a.loc, {
		start: { line: 1, column: 5, character: 5 },
		end: { line: 1, column: 12, character: 12 }
	});
	for (const plain of [b, c]) {
		deepStrictEqual(plain.loc, {
			start: { line: 1, column: plain.start },
			end: { line: 1, column: plain.end }
		});
	}
});

test('parse: the source type is forwarded, unset when not named', () => {
	const { engine, calls } = fake_engine();
	const api = create_parse_api(engine);
	api.parse_typescript('x', { sourceType: 'script' });
	api.parse_typescript('x');
	api.parse_typescript('x', { sourceType: 'module' });
	api.parse_svelte('x', { sourceType: undefined });
	deepStrictEqual(
		calls.map((c) => c.source_type),
		['script', undefined, 'module', undefined]
	);
});

test('parse and format: the dialect is forwarded, unset when not named', () => {
	const { engine, calls } = fake_engine();
	const api = { ...create_parse_api(engine), ...create_format_api(engine.format) };
	for (const op of ['parse', 'format'] as const) {
		api[`${op}_typescript`]('x', { dialect: 'js' });
		api[`${op}_typescript`]('x', { sourceType: 'script', dialect: 'ts' });
		api[`${op}_typescript`]('x');
		api[`${op}_css`]('x', { dialect: undefined });
	}
	const each = [
		[undefined, 'js'],
		['script', 'ts'],
		[undefined, undefined],
		[undefined, undefined]
	];
	deepStrictEqual(
		calls.map((c) => [c.source_type, c.dialect]),
		[...each, ...each]
	);
});

test('parse: a refused bag never reaches the engine', () => {
	const { engine, calls } = fake_engine();
	const api = create_parse_api(engine);
	throws_type_error(
		() => api.parse_svelte('x', { sourceType: 'module' }),
		"parse option 'sourceType' is only supported for TypeScript"
	);
	throws_type_error(
		() => api.parse_css('x', { locations: 'yes' }),
		"parse option 'locations' must be a boolean (got 'yes')"
	);
	strictEqual(calls.length, 0);
});

test('format: the source type forwarded, `locations` unknown', () => {
	const { engine, calls } = fake_engine();
	const api = create_format_api(engine.format);
	deepStrictEqual(api.format_typescript('x', { sourceType: 'script' }), {
		ok: true,
		code: 'formatted:x'
	});
	deepStrictEqual(api.format_css('a{}'), { ok: true, code: 'formatted:a{}' });
	deepStrictEqual(
		calls.map((c) => [c.language, c.source_type]),
		[
			['typescript', 'script'],
			['css', undefined]
		]
	);
	throws_type_error(
		() => api.format_typescript('x', { locations: false }),
		"unknown format option 'locations' (expected 'sourceType' or 'dialect')"
	);
	throws_type_error(
		() => api.format_svelte('x', { locations: false }),
		"unknown format option 'locations' (this export takes no options)"
	);
	throws_type_error(
		() => api.format_css('x', { sourceType: 'script' }),
		"format option 'sourceType' is only supported for TypeScript"
	);
});

test('a non-string source is refused before the engine sees it', () => {
	const { engine, calls } = fake_engine();
	const api = { ...create_parse_api(engine), ...create_format_api(engine.format) };
	for (const [name, noun] of [
		['parse_typescript', 'parse'],
		['parse_svelte', 'parse'],
		['format_css', 'format']
	] as const) {
		for (const [source, got] of [
			[42, 'number'],
			[null, 'null'],
			[undefined, 'undefined'],
			[{}, 'object']
		] as const) {
			throws(
				() => (api[name] as (source: unknown) => unknown)(source),
				(error: unknown) =>
					error instanceof TypeError &&
					error.message === `${noun} source must be a string (got ${got})`
			);
		}
	}
	strictEqual(calls.length, 0);
});

test('the facade builds exactly the engine families it is handed', () => {
	const { engine } = fake_engine();
	deepStrictEqual(Object.keys(create_format_api(engine.format)).sort(), [
		'format_css',
		'format_svelte',
		'format_typescript'
	]);
	deepStrictEqual(Object.keys(create_parse_api({ parse: engine.parse })).sort(), [
		'parse_css',
		'parse_svelte',
		'parse_typescript'
	]);
});

test('every function the facade builds is named for its export', () => {
	const { engine } = fake_engine();
	const api = { ...create_parse_api(engine), ...create_format_api(engine.format) };
	for (const [name, f] of Object.entries(api)) strictEqual(f.name, name);
});

test('a source that is not well-formed UTF-16 is refused, naming its offset', () => {
	const { engine, calls } = fake_engine();
	const api: Record<string, (source: string) => unknown> = {
		...create_parse_api(engine),
		...create_format_api(engine.format)
	};
	for (const [source, offset] of [
		['\uD800', 0],
		['"\uD800"', 1],
		['a\uDC00', 1],
		// a high surrogate whose follower is not a low one, and a pair in reverse order
		['\uD83D😀', 0],
		['😀\uDE00\uD83D', 2],
		['ok\uD83D', 2]
	] as const) {
		for (const [name, f] of Object.entries(api)) {
			const noun = name.startsWith('format_') ? 'format' : 'parse';
			throws_type_error(
				() => f(source),
				`${noun} source must be well-formed UTF-16 (a lone surrogate at offset ${offset})`
			);
		}
	}
	strictEqual(calls.length, 0, 'a refused source never reaches the engine');
	// a pair is well-formed, astral characters included
	deepStrictEqual(api.format_typescript!('"😀"'), { ok: true, code: 'formatted:"😀"' });
	// the same answers on a runtime without `String.prototype.isWellFormed` (an older
	// browser), where the scan alone decides
	const descriptor = Object.getOwnPropertyDescriptor(String.prototype, 'isWellFormed');
	delete (String.prototype as { isWellFormed?: unknown }).isWellFormed;
	try {
		deepStrictEqual(api.format_typescript!('"😀"'), { ok: true, code: 'formatted:"😀"' });
		throws_type_error(
			() => api.parse_css!('a\uD800'),
			'parse source must be well-formed UTF-16 (a lone surrogate at offset 1)'
		);
	} finally {
		if (descriptor) Object.defineProperty(String.prototype, 'isWellFormed', descriptor);
	}
});

/**
 * The whole published surface over an engine whose every call ends on `make()` (a fresh
 * value per call): throwing it, or returning it in the product's place.
 */
function failing_api(make: () => unknown, mode: 'throw' | 'return') {
	const calls: Array<string> = [];
	const family = (op: string) =>
		Object.fromEntries(
			['svelte', 'typescript', 'css'].map((language) => [
				language,
				() => {
					calls.push(`${op}_${language}`);
					if (mode === 'throw') throw make();
					return make();
				}
			])
		);
	const engine = { parse: family('parse') };
	const api: Record<string, (source: any, options?: unknown) => unknown> = {
		...create_parse_api(engine),
		...create_format_api(family('format'))
	};
	return { api, calls };
}

/** `failing_api` over an engine that throws. */
const throwing_api = (make_thrown: () => unknown) => failing_api(make_thrown, 'throw');

/** What `f` throws. */
const caught = (f: () => unknown): unknown => {
	try {
		f();
	} catch (error) {
		return error;
	}
	throw new Error('expected a throw');
};

const PUBLISHED = [
	'parse_svelte',
	'parse_typescript',
	'parse_css',
	'format_svelte',
	'format_typescript',
	'format_css'
];

/** A failure as the engines return one, `kind` its error's. */
const engine_failure = (kind: string) => ({
	ok: false,
	error: {
		kind,
		message: "Expected ';', found 'y'",
		frame: '2:3 x y\n      ^ here',
		start: 9,
		end: 9,
		loc: { start: { line: 2, column: 2 }, end: { line: 2, column: 2 } }
	}
});

test("a returned engine failure of kind 'parse' or 'too_deep' is the result, copied", () => {
	for (const kind of ['parse', 'too_deep']) {
		let last: any;
		const { api } = failing_api(() => (last = engine_failure(kind)), 'return');
		for (const name of PUBLISHED) {
			// the engine's object, copied key for key: nothing added, nothing reordered
			const result = api[name]('x\nx y');
			deepStrictEqual(result, last, `${kind} ${name}`);
			deepStrictEqual(Object.keys(result.error), Object.keys(last.error), `${kind} ${name}`);
			notStrictEqual(result, last, `${kind} ${name}`);
		}
	}
});

test("a failure built in another realm comes back in the caller's", () => {
	// the N-API addon builds its failures in the host's main realm, which a vitest vm pool
	// or a `node:vm` caller does not share
	const foreign = runInNewContext(
		`({ok: false, error: {kind: 'parse', message: 'm', frame: 'f', start: 0, end: 0,
			loc: {start: {line: 1, column: 0}, end: {line: 1, column: 0}}}})`
	);
	const { api } = failing_api(() => foreign, 'return');
	for (const name of PUBLISHED) {
		const result = api[name]('x') as any;
		strictEqual(Object.getPrototypeOf(foreign) === Object.prototype, false, 'the control');
		for (const value of [result, result.error, result.error.loc]) {
			strictEqual(Object.getPrototypeOf(value), Object.prototype, name);
		}
		strictEqual(Object.getPrototypeOf(result.error.loc.start), Object.prototype, name);
		strictEqual(Object.getPrototypeOf(result.error.loc.end), Object.prototype, name);
		deepStrictEqual(JSON.stringify(result), JSON.stringify(foreign), name);
	}
});

test("format_svelte's returned refusal is the result; every other export throws it", () => {
	let last: unknown;
	const { api } = failing_api(() => (last = engine_failure('refused')), 'return');
	for (const name of PUBLISHED) {
		if (name === 'format_svelte') {
			deepStrictEqual(api[name]('x'), last, name);
			continue;
		}
		// only format_svelte refuses a source that parses: from any other export, typed to fail
		// with a parse failure alone, it is an engine bug
		const error = caught(() => api[name]('x')) as Error;
		strictEqual(
			error.message,
			'internal error: the engine returned neither its product nor a failure',
			name
		);
		strictEqual(error.cause, last, name);
	}
});

test('a malformed returned failure is thrown as an engine bug, the value its cause', () => {
	const complete = engine_failure('parse');
	const without = (key: string) => {
		const error: Record<string, unknown> = { ...complete.error };
		delete error[key];
		return { ok: false, error };
	};
	const values: Array<() => unknown> = [
		// a string is a format's product, so neither of these is reachable as a failure there —
		// but a parse's product must be `{ok: true, ast}`
		() => ({ ok: false }),
		() => ({ ok: false, error: null }),
		() => ({ ok: 'false', error: complete.error }),
		() => ({ ok: false, error: { ...complete.error, kind: 'enum' } }),
		// the strip's retired refusal kind, which no export returns
		() => ({ ok: false, error: { ...complete.error, kind: 'unsupported' } }),
		() => ({ ok: false, error: { ...complete.error, start: 1.5 } }),
		() => ({ ok: false, error: { ...complete.error, end: '9' } }),
		() => ({ ok: false, error: { ...complete.error, loc: null } }),
		() => ({ ok: false, error: { ...complete.error, loc: {} } }),
		() => ({
			ok: false,
			error: { ...complete.error, loc: { ...complete.error.loc, start: { line: 2 } } }
		}),
		() => ({
			ok: false,
			error: {
				...complete.error,
				loc: { ...complete.error.loc, end: { line: 2, column: 2.5 } }
			}
		}),
		() => ({
			ok: false,
			error: {
				...complete.error,
				loc: { ...complete.error.loc, start: { line: '2', column: 2 } }
			}
		}),
		() => without('message'),
		() => without('frame'),
		() => without('start'),
		() => without('end'),
		() => without('loc'),
		() => 42,
		() => null,
		() => undefined
	];
	for (const make of values) {
		let last: unknown;
		const { api } = failing_api(() => (last = make()), 'return');
		for (const name of PUBLISHED) {
			const error = caught(() => api[name]('x')) as Error;
			strictEqual(
				error.message,
				'internal error: the engine returned neither its product nor a failure',
				name
			);
			strictEqual(error.cause, last, name);
		}
	}
});

test("a parse's `{ok: true}` without an `ast` is thrown as an engine bug", () => {
	for (const returned of [{ ok: true }, { ok: true, json: '{}' }]) {
		const api = create_parse_api({ parse: { typescript: () => returned } });
		const error = caught(() => api.parse_typescript('x')) as Error;
		strictEqual(
			error.message,
			'internal error: the engine returned neither its product nor a failure'
		);
		strictEqual(error.cause, returned);
	}
});

test('anything an engine throws passes through as the same object', () => {
	class RuntimeError extends Error {}
	const values: Array<() => unknown> = [
		// the size cap (or a raw engine's own refusal, reached past the facade): a plain
		// Error with no point
		() => new Error('Source too large: 5 bytes (maximum: 4 bytes / 4 GiB)'),
		// a WASM trap, and V8's stack exhaustion
		() => new RuntimeError('unreachable'),
		() => new RangeError('Maximum call stack size exceeded'),
		// a thrown failure-shaped value is still a throw: a failure is returned, never thrown
		() => engine_failure('parse'),
		// not an object at all
		() => 'a string',
		() => undefined
	];
	for (const make of values) {
		let last: unknown;
		const { api } = throwing_api(() => (last = make()));
		for (const name of PUBLISHED) {
			const error = caught(() => api[name]('x'));
			strictEqual(error, last, name);
		}
	}
});

test('argument refusals stay TypeErrors and never reach the engine', () => {
	const { api, calls } = failing_api(() => engine_failure('parse'), 'return');
	for (const name of PUBLISHED) {
		strictEqual(caught(() => api[name](42)) instanceof TypeError, true, name);
		strictEqual(caught(() => api[name]('x', { nope: true })) instanceof TypeError, true, name);
	}
	strictEqual(calls.length, 0);
});

test('an options read that throws reaches the caller as itself, before any engine call', () => {
	// the bag is read ahead of the engine call, so its throw reaches the caller as itself
	// and no engine runs
	const pointed = new Error('from the bag');
	const bag = new Proxy(
		{},
		{
			ownKeys() {
				throw pointed;
			}
		}
	);
	const { api, calls } = throwing_api(() => new Error('engine'));
	for (const name of PUBLISHED) {
		strictEqual(
			caught(() => api[name]('x', bag)),
			pointed,
			name
		);
	}
	strictEqual(calls.length, 0);
});
