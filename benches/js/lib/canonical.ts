/**
 * Canonical implementation wrappers (prettier + svelte/compiler)
 *
 * Uses the same approach as tsv_debug's sidecar for consistency.
 */

import { PrettierCache, prettier_cache_enabled } from './prettier_cache.ts';
import {
	BaseImplementation,
	CANONICAL_PARSER_ROWS,
	type InitScope,
	is_js_path,
	type Language,
	LANGUAGE_EXTENSIONS,
	LANGUAGE_PRETTIER_PARSERS,
	LANGUAGES,
	type ParseGoal
} from './types.ts';
import type { CanonicalVersions } from './versions.ts';
import { assert_format_config_landed, FORMAT_CONFIG_PROBES } from './format_config_probe.ts';
import {
	assert_parser_rejects_invalid,
	assert_tool_rejects_invalid_async,
	surface_embedded_format_errors
} from './reject_probe.ts';

/** Prettier module */
interface PrettierModule {
	format: (source: string, options: Record<string, unknown>) => Promise<string>;
}

/** Parser function type */
type ParserFn = (source: string) => unknown;

/** Shared empty plugins array — hoisted so the timed loop doesn't allocate one per call. */
const NO_PLUGINS: unknown[] = [];

/**
 * Prettier formatting options, fixed to tsv's settings and passed explicitly on
 * every call. Mirrors the inline options in the fixture oracle
 * (`crates/tsv_debug/sidecar/sidecar.ts`), the source of truth for fixture
 * correctness — tsv ships no prettier config file, so the corpus oracle reads
 * none either. Keep these two option sets identical — `npm run pins:audit` gates
 * it (a differing value OR a one-sided addition fails), so the invariant is checked
 * rather than merely stated.
 *
 * `init` proves they LAND (`lib/format_config_probe.ts`). Prettier accepts an
 * unrecognized option key SILENTLY — no throw, no warning through the API
 * (verified: renaming all four drops the output to 2-space indent, double quotes,
 * width 80) — and this bag is the one whose loss is worst, because it is not one
 * row among many: it is the DENOMINATOR of every published `Nx`, and the divergence
 * ORACLE `corpus:compare:format` grades tsv against. A silent drop here would move
 * every ratio in the report and manufacture thousands of false divergences.
 */
const PRETTIER_OPTIONS = {
	useTabs: true,
	printWidth: 100,
	singleQuote: true,
	trailingComma: 'none'
} as const;

export class CanonicalImplementation extends BaseImplementation {
	readonly versions: CanonicalVersions;

	#prettier: PrettierModule | null = null;
	#format_cache: PrettierCache | null = null;
	// deno-lint-ignore no-explicit-any
	#prettier_svelte: any = null;
	/** The svelte plugin wrapped in its plugins array, hoisted out of the per-call path. */
	#svelte_plugins: unknown[] = [];
	// deno-lint-ignore no-explicit-any
	#svelte_compiler: any = null;
	// deno-lint-ignore no-explicit-any
	#acorn_ts_parser: any = null;
	/** Plain acorn, for a JS path (`parse`). */
	// deno-lint-ignore no-explicit-any
	#acorn_js_parser: any = null;
	/**
	 * Per-language parse entry points, built ONCE in `init()`.
	 *
	 * This was a getter returning a fresh object of three closures, so every timed
	 * parse call allocated four objects before doing any parse work — harness-side
	 * allocation charged to the ORACLE row, which belongs to no impl. Hoisted for
	 * the same reason `NO_PLUGINS` and `#svelte_plugins` are, and matching the
	 * `*Tables` fields in `lib/ffi.ts` / `lib/napi.ts` / `lib/wasm.ts`.
	 */
	#parse_fns: Record<Language, ParserFn> | null = null;

	readonly parse_languages = LANGUAGES;
	readonly format_languages = LANGUAGES;

	constructor(versions: CanonicalVersions) {
		super();
		this.versions = versions;
	}

	/** Get initialized prettier or throw */
	get #prettier_checked(): PrettierModule {
		if (!this.#prettier) throw new Error('Prettier not initialized');
		return this.#prettier;
	}

	/**
	 * Load the oracles and prove them. Unscoped, that is all five modules and every
	 * probe — what pre-flight and the gates want. With a `scope` (a timed row's own
	 * process) it is only what that row calls, probed on that row's language alone:
	 *
	 * | row                  | loads                                         |
	 * | -------------------- | --------------------------------------------- |
	 * | parse / typescript   | acorn + acorn-typescript                      |
	 * | parse / svelte, css  | svelte/compiler                               |
	 * | format / typescript, css | prettier                                  |
	 * | format / svelte      | prettier + prettier-plugin-svelte (which imports svelte/compiler itself) |
	 *
	 * This impl is three engines behind one slot, and they share code: the
	 * `svelte/compiler` the `parse/svelte` row times parses through the same `acorn`
	 * the `parse/typescript` row extends. (The plugin `require`s its own copy of the
	 * compiler — the CJS bundle, a separate instance — so the format row shares no
	 * code with the parse rows, only the heap.) Loading all of it into a row's process
	 * would leave the other rows' probes shaping the type feedback of code the row is
	 * about to be timed on, and their allocations sizing its collector.
	 */
	async init(scope?: InitScope): Promise<void> {
		// Before the first format call: without it the svelte plugin echoes an embedded
		// block it failed on and returns normally (`lib/reject_probe.ts`).
		surface_embedded_format_errors();

		const formats = scope === undefined || scope.operation === 'format';
		const parses = scope === undefined || scope.operation === 'parse';
		const languages: ReadonlyArray<Language> = scope === undefined ? LANGUAGES : [scope.language];
		const needs_prettier = formats;
		const needs_plugin = formats && languages.includes('svelte');
		const needs_svelte = parses && (languages.includes('svelte') || languages.includes('css'));
		const needs_acorn = parses && languages.includes('typescript');

		// Load dependencies in parallel
		const [prettier_mod, prettier_svelte_mod, svelte_mod, acorn_mod, acorn_ts_mod] =
			await Promise.all([
				needs_prettier ? import('prettier') : null,
				needs_plugin ? import('prettier-plugin-svelte') : null,
				needs_svelte ? import('svelte/compiler') : null,
				needs_acorn ? import('acorn') : null,
				needs_acorn ? import('@sveltejs/acorn-typescript') : null
			]);
		this.#prettier = prettier_mod as PrettierModule | null;
		this.#prettier_svelte = prettier_svelte_mod;
		// Hoisted once so the bench's timed loop doesn't allocate a fresh plugins
		// array per format call (the other option fields vary per call and stay inline).
		this.#svelte_plugins = prettier_svelte_mod ? [prettier_svelte_mod] : [];
		this.#svelte_compiler = svelte_mod;
		// Create TypeScript parser once (acorn.Parser.extend is expensive)
		if (acorn_mod && acorn_ts_mod) {
			// deno-lint-ignore no-explicit-any
			this.#acorn_ts_parser = acorn_mod.Parser.extend(acorn_ts_mod.tsPlugin() as any);
			this.#acorn_js_parser = acorn_mod.Parser;
		}

		// Build the parse table once — see `#parse_fns`. Each closure keeps its own
		// null check: it costs nothing and leaves the closure self-describing.
		this.#parse_fns = {
			svelte: (source) => {
				if (!this.#svelte_compiler) throw new Error('Svelte compiler not initialized');
				return this.#svelte_compiler.parse(source, { modern: true });
			},
			typescript: (source) => {
				if (!this.#acorn_ts_parser) throw new Error('Acorn not initialized');
				return this.#acorn_ts_parser.parse(source, {
					sourceType: 'module',
					ecmaVersion: 2025,
					locations: true
				});
			},
			css: (source) => {
				if (!this.#svelte_compiler) throw new Error('Svelte compiler not initialized');
				return this.#svelte_compiler.parseCss(source);
			}
		};

		// Assert the pins actually LANDED, per language — see `PRETTIER_OPTIONS`, and
		// `lib/format_config_probe.ts` for why the check is behavioral. Prettier is the
		// only impl here whose probe runs on all three languages for coverage rather
		// than corroboration: each routes through a different printer (typescript,
		// postcss, prettier-plugin-svelte), and the plugin is loaded separately, so the
		// svelte pass is also the standing proof that the options reach it.
		//
		// This is `init_required`, so a failure STOPS THE RUN rather than dropping a
		// row, and that is the same rule the optional impls follow, not a different one:
		// a probe failure withdraws whatever the bad config contaminates. For an
		// alternative that is its own row. For the baseline there is no row to withdraw
		// — it is what every other row is a ratio against, and the oracle
		// `corpus:compare:format` and the conformance driver grade tsv against — so the
		// contaminated unit is the whole run.
		//
		// A scoped init asks only its own row's question — the probe is that row's call
		// on that row's language, so it proves what the process is about to time and
		// runs nothing else through the engine first.
		for (const language of languages) {
			if (formats) {
				assert_format_config_landed(
					'prettier',
					language,
					await this.format_async(FORMAT_CONFIG_PROBES[language], language)
				);
				// And that a syntax error still THROWS on each of the three printers. The
				// svelte pass is the one with teeth: it fails if the embedded-block fallback
				// above ever stops being switched off, which would hand the baseline free
				// files in its timed sweep — the denominator of every published `Nx`.
				await assert_tool_rejects_invalid_async('prettier', 'format_async', language, (source) =>
					this.format_async(source, language)
				);
			}
			if (parses) {
				// The three oracle parsers, on the same terms: each reference row's accept is
				// "it did not throw", and on the conformance surface that accept set is what
				// the published coverage is graded against.
				// At every goal: an explicit one re-parses TypeScript past the default parser.
				assert_parser_rejects_invalid(CANONICAL_PARSER_ROWS[language], [language], (s, l, goal) =>
					this.parse(s, l, goal)
				);
			}
		}
	}

	/**
	 * Opt into the content-addressed prettier-output cache (`lib/prettier_cache.ts`)
	 * for `format_async` — used by `corpus:compare:format` and the conformance
	 * driver ONLY (never the bench, which times prettier; never the fixture
	 * validator, which live-verifies by design). Returns the cache so the caller
	 * can report hit/miss stats, or null when `TSV_PRETTIER_CACHE=0` disables it.
	 */
	enable_format_cache(): PrettierCache | null {
		if (!prettier_cache_enabled()) return null;
		this.#format_cache = new PrettierCache(this.versions, JSON.stringify(PRETTIER_OPTIONS));
		return this.#format_cache;
	}

	/**
	 * Parse `source` with the language's oracle. A `source_path` that names JS is read by plain
	 * acorn, where a `<` behind an operand is a comparison, and by acorn-typescript only where
	 * acorn refuses it: tsv takes a type annotation in a `.js` file, which acorn can't grade.
	 * A caller that passes no path, as every timed row does, gets acorn-typescript.
	 */
	parse(source: string, language: Language, goal?: ParseGoal, source_path?: string): unknown {
		if (language === 'typescript' && source_path !== undefined && is_js_path(source_path)) {
			if (!this.#acorn_js_parser) throw new Error('Acorn not initialized');
			try {
				return this.#acorn_js_parser.parse(source, {
					sourceType: goal ?? 'module',
					ecmaVersion: 2025,
					locations: true
				});
			} catch {
				// not JS to acorn: acorn-typescript's verdict and error below
			}
		}
		// A test262 goal overrides the default module `sourceType` so acorn scores
		// each script-goal file at its declared goal (e.g. `await` as an ordinary
		// identifier), matching how tsv is measured — the fairness point of the
		// conformance surface's goal-awareness.
		if (goal && language === 'typescript') {
			if (!this.#acorn_ts_parser) throw new Error('Acorn not initialized');
			return this.#acorn_ts_parser.parse(source, {
				sourceType: goal,
				ecmaVersion: 2025,
				locations: true
			});
		}
		const parse_fns = this.#parse_fns;
		if (!parse_fns) throw new Error('Canonical parsers not initialized');
		return parse_fns[language](source);
	}

	async format_async(source: string, language: Language, source_path?: string): Promise<string> {
		// Asked of the language that needs it: a scoped init (`init`) loads the plugin for
		// a svelte row alone, and prettier itself is checked at the call below.
		if (language === 'svelte' && !this.#prettier_svelte) {
			throw new Error('Prettier Svelte plugin not initialized');
		}

		const plugins = language === 'svelte' ? this.#svelte_plugins : NO_PLUGINS;

		// Real prettier keys its parser off the file extension. The corpus collapses `.js`
		// and `.ts` into one `typescript` Language (tsv formats both through its TS path), but
		// real prettier-on-`.js` (and `.mjs` / `.cjs`) uses **babel** (which preserves JSDoc
		// `@type` casts) where prettier-on-`.ts` uses **typescript** (which strips them). When
		// the caller hands us the real path, route a JS file through `babel` so the oracle
		// matches what a real on-disk `.js` or `.mjs` run produces (a real `.cjs` is read as
		// CommonJS only, `file.js` as a module first) — otherwise every one carrying a JSDoc cast reads
		// as the `jsdoc_type_cast_parens` divergence against tsv's (correct) uniform
		// preservation. `.ts`/`.svelte`/`.css` keep the synthetic `file.<ext>`.
		const is_js = language === 'typescript' && source_path !== undefined && is_js_path(source_path);
		const parser = is_js ? 'babel' : LANGUAGE_PRETTIER_PARSERS[language];
		const ext = is_js ? '.js' : LANGUAGE_EXTENSIONS[language];

		// Pass a filepath so prettier applies extension-specific heuristics, matching how a
		// real on-disk file is formatted (and how the tsv_debug sidecar invokes prettier). Without
		// it, prettier can't tell a `.ts` file from `.tsx` and force-adds the JSX-disambiguating
		// trailing comma to single-type-param arrows (`<T,>`) that a real `.ts` run never emits —
		// see prettier's `shouldForceTrailingComma` in src/language-js/print/type-parameters.js.
		const filepath = `file${ext}`;

		if (this.#format_cache) {
			const cached = await this.#format_cache.get(source, parser, filepath);
			if (cached !== null) return cached;
		}
		const output = await this.#prettier_checked.format(source, {
			parser,
			filepath,
			plugins,
			...PRETTIER_OPTIONS
		});
		// Success-only put (a throw above skips it; `put` itself rejects '').
		if (this.#format_cache) await this.#format_cache.put(source, parser, filepath, output);
		return output;
	}

	dispose(): void {
		this.#parse_fns = null;
		this.#prettier = null;
		this.#prettier_svelte = null;
		this.#svelte_compiler = null;
		this.#acorn_ts_parser = null;
		this.#acorn_js_parser = null;
	}
}
