// tsv_debug's oracle sidecar: a long-running Node process that answers JS tool requests,
// JSON lines over stdio. `crates/tsv_debug/src/sidecar/actor.rs` runs it in place from this
// package directory under `node --permission`, with a read grant on the directory alone.
//
// ⚠ The oracle is this package's install: `package.json` pins the five canonical packages
// exactly, and `package-lock.json` pins the whole tree beneath them. The lock is what fixes the
// oracle's own dependencies, which float on THEIR declared ranges, and one of them — `esrap`,
// which PRINTS the JS `compile()` returns — is the effective oracle for every compile fixture
// (svelte depends on it by a caret range). `benches/js/package.json` pins the same five
// versions for the bench, and `pins:audit` (scripts/check_canonical_pins.ts, gated in
// `npm run check`) holds the two manifests and the lock together. The actor refuses an
// install that differs from the lock, so what runs is what the lock says.
//
// Bumping prettier / svelte / acorn / @sveltejs/acorn-typescript / prettier-plugin-svelte
// is NOT a routine refresh — it re-baselines the entire fixture corpus (these tools define
// every fixture's expected.json + output_prettier.* and every compile fixture's
// expected_server.js). The command sequence lives in one place, docs/benchmarks.md
// §"Canonical baseline is coupled"; follow it rather than a copy here.
//
// One `acorn` instance serves both the parser and the TypeScript plugin, which extends
// `acorn.Parser` and imports `acorn` itself for its token types: npm installs the tree flat,
// so every importer resolves the same `node_modules/acorn`, and `pins:audit` refuses a lock
// that nests a second copy.

import type { Token } from 'acorn';
import { readFileSync } from 'node:fs';

/**
 * The exit code of a sidecar started by another runtime's `node`, which the actor reports as
 * not Node (`NOT_NODE_EXIT` in `actor.rs`).
 */
const NOT_NODE_EXIT = 78;

// The fixtures are baselined against this oracle as Node runs it. Deno and Bun each answer to
// `node` in places (`deno task` puts a `node` that runs Deno on `PATH` when no Node is
// installed) and would run the same file with a different engine, so they are refused.
if ('Deno' in globalThis || 'Bun' in globalThis) {
	process.stderr.write(
		`the sidecar runs on Node alone, and ${process.execPath} is ${'Deno' in globalThis ? 'Deno' : 'Bun'}\n`
	);
	process.exit(NOT_NODE_EXIT);
}

// The oracle loads only past the refusal above, so another runtime never loads or evaluates it:
// static imports would, before this module's first line runs. One `await` each, in the order
// static imports would evaluate them.
const prettier = await import('prettier');
const { default: prettierPluginSvelte } = await import('prettier-plugin-svelte');
const { compile: svelteCompile, parse: svelteParse, parseCss } = await import('svelte/compiler');
const acorn = await import('acorn');
const { tsPlugin } = await import('@sveltejs/acorn-typescript');

/** The canonical packages, whose installed versions `__version_info` reports. */
const ORACLES = [
	'prettier',
	'prettier-plugin-svelte',
	'svelte',
	'acorn',
	'@sveltejs/acorn-typescript'
] as const;

/** The version of `name` as installed beside this file (its own `package.json`). */
function installed_version(name: string): string {
	const url = new URL(`./node_modules/${name}/package.json`, import.meta.url);
	return (JSON.parse(readFileSync(url, 'utf8')) as { version: string }).version;
}

// Create TypeScript-enabled parser
const ParserWithTS = acorn.Parser.extend(tsPlugin() as any);

// --- Svelte render key (browser-visible render fingerprint) ------------------------------
// Svelte 5 trims render-time whitespace at COMPILE time and bakes the result into the
// server template strings, but it does NOT collapse inter-node whitespace runs — that is
// the browser's job. So two authorings that render identically in a browser can compile to
// server JS that differs only in collapsible whitespace. The render KEY reduces compiled
// server JS to the browser-visible render so those authorings compare equal:
//
//   1. bakedSkeleton — read the compiled JS's tokens and collect the static text of every
//      template literal, replacing each `${…}` interpolation with a HOLE. Script logic
//      (non-template-literal code) and script string contents are NOT collected, so a
//      `<script>` reformatting (quotes, semicolons, parens) that leaves the template
//      unchanged produces the SAME skeleton.
//   2. renderKey — strip HTML comments (not visible), collapse ASCII whitespace runs to one
//      space (the browser model), and trim. Two sources with equal keys render identically,
//      save the blind spots listed at `HOLE` below.
//
// ⚠️ HOLE is a NON-WHITESPACE sentinel on purpose. A hole is unknown rendered content, not a
// space: modeling it as ' ' merged the hole with adjacent whitespace, making the key blind to
// exactly the class this oracle exists to refuse — a formatter injecting or deleting rendered
// whitespace BESIDE an expression or a template-chunk boundary. `{x}{z}` keyed equal to
// `{x} {z}` (the compiled bytes differ by a real rendered space), and `a{@render f()}b` keyed
// equal to `a {@render f()} b`. With a sentinel the hole is content: whitespace beside it is
// preserved by the collapse and compared, while whitespace-only differences the compiler
// erases never reach the key at all (the compiled bytes are equal first). A literal U+0001
// in the source would collide with the sentinel (the compiler passes it through), but every
// consumer compares a source against its own formatted self or two related authorings, and
// the formatter never swaps an expression for a control character — so the collision is
// unreachable today; escape literal `\x01` in the chunks before substitution if the key ever
// grades adversarial pairs.
//
// ⚠️ Three known blind spots, all open. Two follow from reading the compiled TEMPLATE, and the
// last from compiled output that isn't JS:
//
// - Whitespace never merges across a nested `<script>` / `<style>`. The compiler pushes one as
//   a template literal of its own (`$$renderer.push(`<script>…</script>`)`), so the chunks on
//   either side are joined by HOLEs and `pushFlow` strips the element between them: the runs
//   beside it are compared separately instead of as the one run the browser collapses.
//   `a<script>…</script> b` and `a⏎<script>…</script>⏎b` render the same page (the element has
//   no box), yet key as `a␁␁ b` against `a ␁␁ b` — a false VISIBLE.
// - The key knows only the tags spelled in the template. A `<svelte:element this="pre">`
//   compiles to a runtime tag name, so its content reaches `pushFlow` as flow text and is
//   collapsed: `a   b` and `a b` inside it key equal although the browser preserves the run —
//   a false same-render ("cosmetic"), the direction this oracle otherwise refuses.
// - Output that acorn can't parse is read by its tokenizer alone (`compiledTokens`), whose
//   guess between a regex and a division can be wrong. That usually throws, which leaves the
//   component without a key, but one that doesn't can read code as template text or lose
//   template text, and then err in either direction.
const HOLE = '\x01';

const { f_expr } = (acorn as any).tokContexts; // exported, but missing from acorn's types

/**
 * Acorn, with its slip over an anonymous `async function` expression mended. Its parser marks
 * the function as an expression only once it has read the `(` after it, so the mark lands on
 * the parenthesis, and a `/` after the body then opens a regex where it divides
 * (`async function () {} / 2`).
 */
const CompiledParser = acorn.Parser.extend(
	(Base: any) =>
		class extends Base {
			overrideContext(context: unknown): void {
				if (context === f_expr && this.type === acorn.tokTypes.parenL) {
					this.context[this.context.length - 2] = context;
				} else {
					super.overrideContext(context);
				}
			}
		} as any
);

/**
 * The tokens of compiled JS, read by acorn's parser, since only the grammar settles what is
 * code: a quote or a backtick inside a regex or a comment opens nothing, and whether a `/`
 * opens a regex depends on what stands before it.
 *
 * Some of what `compile()` returns isn't JS: it keeps the TS it doesn't erase (an `abstract`
 * member, an `export =`), and esrap can print a comment where the grammar takes none. Acorn's
 * tokenizer reads those alone, telling a regex from a division by the tokens before it.
 *
 * Throws on code that neither can read, so such a component gets no key.
 */
function compiledTokens(code: string): Token[] {
	const options = { ecmaVersion: 'latest', sourceType: 'module' } as const;
	const tokens: Token[] = [];
	try {
		CompiledParser.parse(code, { ...options, onToken: tokens });
		return tokens;
	} catch {
		return [...acorn.tokenizer(code, options)];
	}
}

/**
 * The static text of every template literal in `code`, `${…}` holed out, in the order the
 * literals close: a literal nested in another's interpolation precedes it.
 *
 * The text is the source spelling with the backslash of each escape dropped, not the cooked
 * value, so an escape never reads as the whitespace or the sentinel it denotes.
 */
function bakedSkeleton(code: string): string {
	const { backQuote, braceL, braceR, dollarBraceL, invalidTemplate, template } = acorn.tokTypes;
	const chunks: string[] = [];
	// What is open, innermost last: a literal's text so far, or `null` for a brace or a hole.
	const open: (string | null)[] = [];
	for (const { type, start, end } of compiledTokens(code)) {
		const literal = open.at(-1);
		if (typeof literal === 'string') {
			// Only a chunk, a hole's `${`, or the closing backtick can stand directly in a literal.
			if (type === template || type === invalidTemplate) {
				open[open.length - 1] = literal + code.slice(start, end).replace(/\\([^])/g, '$1');
			} else if (type === dollarBraceL) {
				open[open.length - 1] = literal + HOLE;
				open.push(null);
			} else if (type === backQuote) {
				chunks.push(literal);
				open.pop();
			}
		} else if (type === backQuote) {
			open.push('');
		} else if (type === braceL) {
			open.push(null);
		} else if (type === braceR) {
			open.pop();
		}
	}
	return chunks.join(HOLE);
}

// Browser whitespace-collapse model. A plain
// `\s+ → ' '` collapse is NOT enough: whitespace adjacent to a BLOCK-level element is
// render-insignificant (the browser drops it), so `</div> <div>` and `</div><div>` render
// identically — while the same whitespace between INLINE elements (`</span> <span>`) IS a
// visible space. The model splits the baked HTML at block-tag boundaries and collapses each
// flow segment independently, so block-boundary whitespace vanishes while inline whitespace
// (and text presence) is preserved. `<pre>` runs are kept verbatim (Svelte preserves them).
//
// Membership is keyed on UNCONDITIONAL `display: block` (or a block-level `display`) in the
// HTML spec's UA stylesheet — a tag whose display is attribute-conditional does NOT belong,
// however it is classified for formatting. `<dialog>` is the standing example and the reason
// this set is not simply `tsv_svelte`'s block set: `dialog:not([open]) { display: none; }` makes the
// attribute-less spelling generate no box at all, so the whitespace on either side stays in
// ONE inline formatting context and collapses to a RENDERED space — `a<dialog>x</dialog>b`
// paints `ab`, its spaced twin paints `a b`. Admitting it would buy a false equivalence, the
// one direction this oracle must never take. `tsv_debug::render_browser::BLOCK_TAGS` is the
// Rust twin of this set (the fallback arm) and `sidecar_block_tags_match` pins them together.
const BLOCK_TAGS = new Set([
	'address',
	'article',
	'aside',
	'blockquote',
	'details',
	'div',
	'dl',
	'dt',
	'dd',
	'fieldset',
	'figure',
	'figcaption',
	'footer',
	'form',
	'h1',
	'h2',
	'h3',
	'h4',
	'h5',
	'h6',
	'header',
	'hgroup',
	'hr',
	'li',
	'main',
	'menu',
	'nav',
	'ol',
	'p',
	'pre',
	'section',
	'summary',
	'table',
	'thead',
	'tbody',
	'tr',
	'td',
	'th',
	'ul'
]);
const BR = '\x00'; // block-boundary sentinel (never appears in HTML)

/**
 * Collapse runs of CSS-collapsible whitespace to one space and strip the segment edges.
 *
 * ⚠️ The class is `[ \t\r\n]`, NOT `\s` and not `[ \t\r\n\f]`, and the trims are spelled out
 * rather than delegated to `String.prototype.trim`. CSS white-space processing reaches only
 * U+0020, U+0009 and segment breaks (U+000A in HTML), so a form feed — and an NBSP, and every
 * other Unicode separator — is rendered CONTENT. Every character this collapses is one it
 * declares invisible, so a class one character too wide makes the oracle answer "same render"
 * for two documents that render differently: with `\f` in the set it reduced
 * `<span>␌<code>a</code>␌</span>` and its space twin to the same key, blind to exactly the
 * form-feed rewrite the render check exists to catch. `.trim()` is wider still — it strips
 * NBSP and U+FEFF. `tsv_debug::render_normalize::is_collapsible_ws` is the Rust twin of this
 * class (the fallback arm), and had the same defect.
 */
function collapseRenderWhitespace(seg: string): string {
	let text = seg.replace(/[ \t\r\n]+/g, ' ');
	if (text.startsWith(' ')) text = text.slice(1);
	if (text.endsWith(' ')) text = text.slice(0, -1);
	return text;
}

function visibleSegments(body: string): string[] {
	const segments: string[] = [];
	// A closed `<pre>…</pre>` run is lifted out whole, so its tags never reach `pushFlow` and
	// its `BLOCK_TAGS` membership is inert here — the run's own edges already split the flow,
	// which is why `</pre>text` was never over-flagged. Membership carries the UNCLOSED case,
	// where the stray `<pre` falls through to the tag replace below.
	const pre_re = /<pre[\s\S]*?<\/pre>/gi;
	let last = 0;
	let m: RegExpExecArray | null;
	const pushFlow = (html: string) => {
		const marked = html
			// A nested <script>/<style> element's content is not visible render — and
			// reformatting the JS/CSS inside it (quotes, spacing) is a formatter
			// normalization, exactly like the top-level instance script the compile arm
			// ignores by construction. Strip the whole block (its raw text would otherwise
			// read as visible flow text).
			.replace(/<script\b[^>]*>[\s\S]*?<\/script>/gi, '')
			.replace(/<style\b[^>]*>[\s\S]*?<\/style>/gi, '')
			.replace(/<!--[\s\S]*?-->/g, '') // comments are not visible render
			.replace(/<\/?([a-zA-Z][\w-]*)\b[^>]*>/g, (_f, tag) =>
				BLOCK_TAGS.has(tag.toLowerCase()) ? BR : ''
			);
		for (const seg of marked.split(BR)) {
			const text = collapseRenderWhitespace(seg);
			if (text) segments.push(`text:${text}`);
		}
	};
	while ((m = pre_re.exec(body))) {
		pushFlow(body.slice(last, m.index));
		segments.push(`pre:${m[0]}`); // <pre> kept verbatim
		last = pre_re.lastIndex;
	}
	pushFlow(body.slice(last));
	return segments;
}

// The browser-visible render key of Svelte source: the baked template skeleton reduced to
// its browser-visible flow segments (block-boundary whitespace dropped, inline whitespace and
// text preserved). Two sources with equal keys render identically in a browser, save the
// blind spots listed at `HOLE`.
function svelteRenderKey(source: string): string {
	const compiled = svelteCompile(source, {
		generate: 'server',
		name: 'C',
		filename: 'C.svelte'
	}).js.code;
	return JSON.stringify(visibleSegments(bakedSkeleton(compiled)));
}

interface Request {
	id: number;
	tool: string;
	content: string;
	options?: Record<string, unknown>;
}

/**
 * Matches any UNPAIRED surrogate — a lead not followed by a trail, or a trail not
 * preceded by a lead. Well-formed pairs are left alone.
 */
const LONE_SURROGATE = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/g;

/**
 * JSON replacer for values that `JSON.stringify` cannot round-trip to the Rust host.
 *
 * - **BigInt** has no JSON form at all — stringify throws — so it becomes its decimal string.
 * - **Lone surrogates** stringify fine (as `\udXXX`) but produce a JSON document that is not
 *   valid UTF-8-encodable text, and `serde_json` rejects it ("unexpected end of hex escape" /
 *   "lone leading surrogate"). They reach us from a source like `'\u{D800}'`, whose AST `value`
 *   acorn carries verbatim. Substituting U+FFFD keeps the response decodable and matches what
 *   tsv's own lexer already emits on the 4-digit `\uD800` path (`char::REPLACEMENT_CHARACTER`),
 *   so both sides of a fixture agree. The AST `value` divergence is documented in
 *   `docs/conformance_svelte.md`; `raw` is unaffected, so the printed output is exact.
 */
function jsonReplacer(_key: string, value: unknown): unknown {
	if (typeof value === 'bigint') return value.toString();
	if (typeof value === 'string' && LONE_SURROGATE.test(value)) {
		// `test` on a `g` regex leaves `lastIndex` mid-string. `replace` zeroes it
		// itself, so this is belt-and-braces against a future reader of the shared
		// module-level regex, not a correctness requirement of the line below.
		LONE_SURROGATE.lastIndex = 0;
		return value.replace(LONE_SURROGATE, '\uFFFD');
	}
	return value;
}

interface Response {
	id: number;
	ok: boolean;
	output?: unknown;
	error?: string;
	duration_ms: number;
}

async function dispatch(
	tool: string,
	content: string,
	options?: Record<string, unknown>
): Promise<unknown> {
	switch (tool) {
		case '__version_info': {
			return {
				runtime: process.versions.node,
				exec_path: process.execPath,
				dependencies: Object.fromEntries(ORACLES.map((name) => [name, installed_version(name)]))
			};
		}

		case 'prettier': {
			// Provide default filepath based on parser to help prettier make correct decisions
			// (e.g., typescript parser without filepath hint might add unnecessary JSX disambiguation)
			const filepath =
				options?.filepath ??
				(options?.parser === 'typescript'
					? 'file.ts'
					: options?.parser === 'svelte'
						? 'file.svelte'
						: options?.parser === 'css'
							? 'file.css'
							: undefined);
			return await prettier.format(content, {
				plugins: [prettierPluginSvelte],
				useTabs: true,
				printWidth: 100,
				singleQuote: true,
				trailingComma: 'none',
				parser: options?.parser as string | undefined,
				filepath: filepath as string | undefined
			});
		}

		case 'svelte-parse': {
			// Return AST object directly - Rust will serialize with tabs
			return svelteParse(content, { modern: true });
		}

		case 'acorn-typescript-parse': {
			// Return AST object directly - Rust will serialize with tabs.
			// `sourceType` follows the parse goal: 'module' (default) or 'script'
			// for standalone-script fixtures (where `await` is an ordinary
			// identifier and `import`/`export`/`import.meta` are errors).
			const sourceType = (options?.sourceType as 'script' | 'module' | undefined) ?? 'module';
			const parse_options = {
				sourceType,
				ecmaVersion: 2025,
				locations: true
			} as const;
			// tsv takes annotations in a JS file, so what acorn refuses acorn-typescript answers
			if (options?.dialect === 'js') {
				try {
					return acorn.Parser.parse(content, parse_options);
				} catch {
					return ParserWithTS.parse(content, parse_options);
				}
			}
			return ParserWithTS.parse(content, parse_options);
		}

		case 'css-parse': {
			// Return AST object directly - Rust will serialize with tabs
			return parseCss(content);
		}

		case 'svelte-compile': {
			// Runes-only, SSR-first compile oracle. A fixed cssHash pins the scoping
			// class to a constant and filename defaults to a constant, so identical
			// input yields byte-identical output across calls (the compiled output
			// embeds no version string at this pin, so no version normalization is
			// needed). `css: 'external'` keeps CSS out of the JS for a clean diff.
			const filename = (options?.filename as string | undefined) ?? 'input.svelte';
			const generate = (options?.generate as 'server' | 'client' | undefined) ?? 'server';
			const dev = (options?.dev as boolean | undefined) ?? false;
			const result = svelteCompile(content, {
				filename,
				generate,
				dev,
				runes: true,
				css: 'external',
				cssHash: () => 'svelte-tsvhash'
			});
			return {
				js: result.js.code,
				css: result.css ? result.css.code : null,
				// Project each warning to the fields the oracle diff needs; start/end
				// are { line, column, character } objects, absent for non-positional warnings.
				warnings: result.warnings.map((w) => ({
					code: w.code,
					message: w.message,
					start: w.start,
					end: w.end
				}))
			};
		}

		case 'svelte-render-key': {
			// The browser-visible render fingerprint (see `svelteRenderKey` above) — the
			// authoritative render-equivalence oracle behind the fixture render-equivalence
			// check. `compile` runs the full semantic ANALYZER, far stricter than
			// `svelte-parse`: it rejects inputs the parser accepts (a TS feature needing a
			// preprocessor, experimental `await`, an illegal default export, a `bind:` to an
			// undeclared or non-assignable target) — errors unrelated to rendering. It throws
			// → the Rust caller falls back to the AST-level render_browser model.
			return svelteRenderKey(content);
		}

		default:
			throw new Error(`Unknown tool: ${tool}`);
	}
}

/**
 * Splits `input` into lines on LF alone, dropping one CR before it, and yields a last line with
 * no LF when there is one. Not `node:readline`, which also ends a line at a lone CR and at
 * U+2028 and U+2029: serde_json writes those two raw inside a request's strings, so a readline
 * split would cut the request in half.
 */
async function* read_lines(input: AsyncIterable<string>): AsyncGenerator<string> {
	let pending = '';
	for await (const chunk of input) {
		pending += chunk;
		let start = 0;
		let lf: number;
		while ((lf = pending.indexOf('\n', start)) !== -1) {
			yield pending.slice(start, pending[lf - 1] === '\r' ? lf - 1 : lf);
			start = lf + 1;
		}
		pending = pending.slice(start);
	}
	if (pending !== '') yield pending;
}

// Main loop: read JSON-lines from stdin, process, write responses to stdout
process.stdin.setEncoding('utf8');
const lines = read_lines(process.stdin);

for await (const line of lines) {
	// Skip empty lines (defensive against stdin noise)
	if (line.trim() === '') continue;

	const start = performance.now();
	let response: Response;

	// Parse request - errors here get a response with id: -1
	let req: Request;
	try {
		req = JSON.parse(line);
	} catch (err) {
		response = {
			id: -1,
			ok: false,
			error: `Invalid JSON request: ${err instanceof Error ? err.message : String(err)}`,
			duration_ms: Math.round(performance.now() - start)
		};
		console.log(JSON.stringify(response, jsonReplacer));
		continue;
	}

	try {
		const output = await dispatch(req.tool, req.content, req.options);
		response = {
			id: req.id,
			ok: true,
			output,
			duration_ms: Math.round(performance.now() - start)
		};
	} catch (err) {
		response = {
			id: req.id,
			ok: false,
			error: err instanceof Error ? err.message : String(err),
			duration_ms: Math.round(performance.now() - start)
		};
	}

	// Use jsonReplacer to handle BigInt values in AST output
	console.log(JSON.stringify(response, jsonReplacer));
}
