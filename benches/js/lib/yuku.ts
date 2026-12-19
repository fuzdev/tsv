/**
 * yuku implementation wrapper — both cores.
 *
 * yuku is a JS/TS parser written in Zig. ONE npm package, `yuku`, holds the whole
 * JS surface — `parse` and the decoder that turns the engine's binary result into a
 * tree — and runs on a `Core`: by default the one it ships, which loads the native
 * N-API addon from its per-platform `@yuku-toolchain/<os>-<arch>` optional dependency
 * and falls back to the WebAssembly copy it inlines when no addon loads; or a `Core`
 * the caller builds and passes as the `core` option. The wasm row builds one from
 * `@yuku-toolchain/wasm`'s `yuku.wasm` (the core as a file, the package's peer for
 * hosts that load WebAssembly only from a file) with no addons, so it can only run
 * the wasm engine. Parse only — no formatter, no Svelte, no CSS, so it contributes
 * rows to `parse/typescript` alone, exactly where oxc-parser sits.
 *
 * **One class drives both cores.** The module, the options and the decoder are the
 * same object either way, so the two rows differ in the engine call alone and carry
 * the identical hazards — a per-core wrapper would be a copy free to drift, which is
 * precisely how the oxc WASI binding once fabricated a 100% coverage row (CLAUDE.md
 * §Known Issues). Where oxc needs two files because its two packages genuinely
 * differ (`oxc.ts` / `oxc_wasm.ts` — different entry points, a consume-once getter
 * on one side), yuku needs one.
 *
 * ⚠ **Both rows assert at init which engine they run** (`assert_engine`), because
 * the default core's fallback is SILENT: an addon that fails to load leaves `parse`
 * running the inlined wasm, so without the check the native row would publish the
 * wasm engine's throughput under the native label, with a clean accept set.
 *
 * The wasm core is raw `WebAssembly` + manual linear-memory copies — no
 * wasm-bindgen, no WASI — so unlike the oxc WASM binding one entry point works
 * under all three runtimes. `init()` compiles the module; the `Core` instantiates it
 * on its first parse. Its parse path copies the encoded source into linear memory,
 * calls in, then copies the result buffer back out — a boundary tax `tsv-wasm` pays
 * half of (it copies the source in the same way but hands its result back as a view
 * of linear memory, the tape decoded in place, where yuku copies its buffer out), and
 * the reason that row belongs beside `tsv-wasm`'s parse row and `oxc-parser-wasm`
 * rather than beside the native ones. ⚠ Both cores are yuku's WHOLE engine: each
 * also carries its analyzer and printer, so their size rows are not parse-only
 * builds (`lib/binary_sizes.ts`).
 */

import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';

import { BaseImplementation, type Language, type ParseGoal } from './types.ts';
import {
	assert_js_mode_swings,
	assert_parser_rejects_invalid,
	assert_semantic_pass_swings
} from './reject_probe.ts';
import type { YukuVersions } from './versions.ts';

/** A yuku diagnostic (the subset the bench reads). */
interface YukuDiagnostic {
	severity: 'error' | 'warning' | 'hint' | 'info';
	message: string;
}

/**
 * yuku's `SourceFile`, what `parse` returns. `program` and `diagnostics` are LAZY
 * memoized getters over the binary buffer the Zig side returned — reading one is what
 * performs the decode. See `parse_yuku`.
 */
interface YukuParseResult {
	readonly program: unknown;
	readonly diagnostics: ReadonlyArray<YukuDiagnostic>;
}

/**
 * A yuku `Core` — opaque here: the wrapper only hands it back to `parse`. Branded so
 * nothing but a constructed core is assignable to the `core` option.
 */
interface YukuCore {
	readonly __yuku_core: unique symbol;
}

/** yuku's parse options (the subset the bench pins). */
interface YukuParseOptions {
	/** The engine to parse on; absent = the core `yuku` ships (native, else its inlined wasm). */
	core?: YukuCore;
	sourceType?: 'script' | 'module' | 'commonjs';
	lang?: 'js' | 'ts' | 'jsx' | 'tsx' | 'dts';
	preserveParens?: boolean;
	semanticErrors?: boolean;
	attachComments?: boolean;
	tokens?: boolean;
}

/** The `yuku` module surface (the one module both rows call). */
interface YukuModule {
	parse: (source: string, options?: YukuParseOptions) => YukuParseResult;
	/**
	 * Builds a core. With no `addons`, the native path is never tried, so `wasm` — here a
	 * loader function — is what every parse runs, called once on the first one.
	 */
	Core: new (options: { wasm: () => WebAssembly.Module }) => YukuCore;
}

/** The wasm core as a file, from yuku's `@yuku-toolchain/wasm` peer package. */
const YUKU_WASM_SPECIFIER = '@yuku-toolchain/wasm/yuku.wasm';

/**
 * Which yuku core a `YukuImplementation` drives — also its bench row name:
 * the `yuku` row is the core the `yuku` package ships, taken through `parse`'s default
 * path (what an install of `yuku` runs, so the row never names the addon itself), `yuku-wasm`
 * the wasm core built from `YUKU_WASM_SPECIFIER`.
 */
export type YukuBinding = 'yuku' | 'yuku-wasm';

/**
 * The pinned option set, shared by both cores (a wasm row adds its `core` to a copy).
 *
 * Every value is set explicitly even where it matches yuku's current default, so
 * an upstream default change can't silently skew the rows — the same rule the
 * formatter rows follow for `printWidth`/`trailingComma` (docs/benchmarks.md
 * §Fairness caveats). Each choice is a payload or work match against the opponents:
 *
 * - `sourceType: 'module'` — yuku's default too, and the goal tsv/acorn parse the
 *   perf corpus at. `parse_yuku` overrides it per file when the harness threads a
 *   test262 goal; pinning it here is what makes that override the only variable.
 * - `lang: 'ts'` — the corpus collapses `.js` and `.ts` into one `typescript`
 *   Language because tsv parses both through its TS path, and the bench hands oxc
 *   a synthetic `file.ts`. Parsing everything as TS matches both. The conformance surface's
 *   JS files override it with `'js'` (`SourceFile.js`).
 * - `preserveParens: true` — yuku's and oxc's shared default (acorn, and so tsv,
 *   effectively parses with it off). Measured on this corpus it is immaterial:
 *   7–14 extra nodes out of ~5,600, a timing delta inside the noise floor. Pinned
 *   to oxc's value so the two span-only rows stay like-for-like rather than
 *   re-baselining oxc's committed numbers over a rounding error.
 * - `semanticErrors: false` — oxc's default too. Enabling it buys a second AST
 *   pass no opponent pays for; `parse_semantic` turns it on for the conformance-only
 *   `yuku+semantic` row.
 * - `attachComments: false` — payload match: neither oxc's `.program` nor tsv's
 *   wire AST carries comments (verified — tsv's wire `Program` has no `comments`
 *   key), so hanging them on nodes would be work the other rows never do.
 * - `tokens: false` — likewise: no opponent row returns a token list.
 */
const PARSE_OPTIONS: YukuParseOptions = {
	sourceType: 'module',
	lang: 'ts',
	preserveParens: true,
	semanticErrors: false,
	attachComments: false,
	tokens: false
};

/** The row's pinned options, in yuku's JS mode for a JS file. The timed path allocates nothing. */
const with_lang = (options: YukuParseOptions, js: boolean | undefined): YukuParseOptions =>
	js ? { ...options, lang: 'js' } : options;

/**
 * Drive `yuku` on one core for one file, applying the two corrections that
 * make the row honest. `options` is the row's pinned bag — `PARSE_OPTIONS`, plus the
 * wasm row's `core`.
 *
 * ⚠ **`parse()` is LAZY.** It runs the Zig parse and copies its binary result out,
 * then returns a `SourceFile` whose memoized getters decode that buffer; the JS AST is
 * built only when `.program` is read. Forcing it
 * is a large measured cost (the per-binding figures live in docs/benchmarks.md
 * §Fairness caveats) — so a row that called `parse()` and discarded the result would report
 * a throughput for a tree nobody built, and would not be measuring the same
 * deliverable as `oxc-parser` (whose `.program` getter `JSON.parse`s) or
 * tsv's default parse row. **Returning `result.program` is what forces the decode: never
 * "simplify" it to `return result`.**
 *
 * ⚠ **The parser is ERROR-TOLERANT — it never throws.** An invalid file yields an
 * empty AST plus `diagnostics`, so without reading them every file would count as
 * accepted and the coverage row would read 100% no matter what. That is exactly the
 * failure the oxc WASI binding's consume-once `errors` getter produced (CLAUDE.md
 * §Known Issues). Only `severity: 'error'` rejects — a warning/hint/info diagnostic
 * is not a parse failure, and treating one as such would under-report coverage.
 *
 * The error gate is a `some()` rather than a `filter()` so the timed happy path
 * allocates nothing the `oxc-parser` row doesn't also allocate (`oxc.ts` gates on
 * `errors.length`); the message array is built only once a file has already failed.
 */
function parse_yuku(
	parser: YukuModule,
	options: YukuParseOptions,
	source: string,
	goal: ParseGoal | undefined
): unknown {
	// A test262 goal overrides the pinned `module` so yuku is scored at the goal the
	// test declares, like tsv/acorn/oxc — otherwise a script-goal `await`-identifier
	// test reads as a failure.
	const result = parser.parse(source, goal ? { ...options, sourceType: goal } : options);

	const diagnostics = result.diagnostics;
	if (diagnostics.some((d) => d.severity === 'error')) {
		const messages = diagnostics.filter((d) => d.severity === 'error').map((d) => d.message);
		throw new Error(`Parse errors: ${JSON.stringify(messages)}`);
	}

	// Forces the lazy decode — the full JS AST, matching `oxc-parser` and
	// tsv's default parse row. See the laziness warning above before touching this line.
	return result.program;
}

/**
 * Assert at init that the pinned options actually REACH the parser, and fail the
 * impl loudly if they don't.
 *
 * The module is consumed through a cast (the house pattern — see `oxc.ts`), so an
 * upstream rename would leave our value inert and silently apply yuku's default
 * instead: the config-vs-engine conflation the fairness rules exist to prevent, and
 * the same hazard `dprint.ts` guards by asserting `getConfigDiagnostics()` is empty.
 * yuku has no diagnostic channel for an unrecognized option key, so the check is
 * behavioral instead.
 *
 * Only the two options whose loss would be SILENT are probed here. `preserveParens`,
 * `semanticErrors`, and `attachComments` are pinned to values that match yuku's
 * own defaults, so a rename there is a no-op by construction (`semanticErrors` is also
 * probed both ways in `init`, for the `yuku+semantic` row):
 *
 * - `lang` — a lost `'ts'` falls back to `'js'`, which would reject the TypeScript
 *   corpus. Loud on its own, but probed anyway so the failure names its cause
 *   instead of surfacing as a mysterious 0% coverage row.
 * - `sourceType` — a lost goal falls back to `'module'`, which would mis-score the
 *   conformance surface's script-goal test262 files against every other tool.
 *
 * Both probes use `await`-as-an-identifier, which is the axis the harness threads
 * the goal FOR (see `SourceFile.goal`) and the one yuku moves: `var await` parses
 * at `script` and errors at `module`. The pair is asymmetric on purpose, and the
 * two prove different things: the `module` probe pins the pinned-and-default goal
 * (a silent upstream flip to `script` would otherwise change what every
 * perf-corpus file is parsed as, since `module` is also what yuku falls back to),
 * while the `script` probe is the only one that can catch a RENAME — it is the one
 * that proves an explicitly-passed `sourceType` reaches the parser at all.
 *
 * Neither probes module syntax, because yuku's script goal is still **permissive**
 * about part of it — `import` and `export` declarations are rejected at
 * `sourceType: 'script'`, but `import.meta` parses cleanly there, where tsv and acorn
 * make it a syntax error. That is a real parser difference, not a dropped option, and
 * it can only widen what yuku accepts on a script-goal file. It costs the coverage
 * surface nothing — a script-goal test262 positive contains no module syntax by
 * definition — but it means a yuku script-goal accept is a weaker claim than a tsv
 * one.
 */
function assert_options_land(
	parser: YukuModule,
	pinned: YukuParseOptions,
	binding: YukuBinding
): void {
	const fail = (option: string, detail: string): never => {
		throw new Error(
			`${binding}: option '${option}' did not land — ${detail}, so the pinned options are not ` +
				`reaching the parser (upstream rename?)`
		);
	};
	const rejects = (source: string, options: YukuParseOptions): boolean =>
		parser.parse(source, options).diagnostics.some((d) => d.severity === 'error');

	if (rejects('const enum E { A }\ntype T = string;\nlet x: T;', pinned)) {
		fail('lang', "TypeScript-only syntax was rejected under `lang: 'ts'`");
	}

	const await_binding = 'var await = 1;';
	if (!rejects(await_binding, pinned)) {
		fail('sourceType', '`var await` parsed cleanly at the pinned `module` goal');
	}
	if (rejects(await_binding, { ...pinned, sourceType: 'script' })) {
		fail('sourceType', "`var await` was rejected at `sourceType: 'script'`");
	}
}

/**
 * Assert at init that the row's parse runs the ENGINE its label names.
 *
 * - **The native row** takes `parse`'s default core, which tries the addon and falls
 *   back to the wasm copy `yuku` inlines when none loads — silently, so a missing or
 *   unloadable addon would leave the row timing the wasm engine under the native label,
 *   with a clean accept set `check_variant_parity` cannot tell apart (upstream's claim is
 *   identical results from both cores). `yuku` exposes no public way to ask which
 *   backend its default core chose, so this reads the `SourceFile`'s core and that core's
 *   memoized backend (`_core.native`: the addon's bindings, or `null` after a fallback).
 *   Those are internals: a rename fails the check loudly rather than passing it, which is
 *   the direction wanted.
 * - **The wasm row** passes a core built with no addons, so it cannot run native code;
 *   the hazard is the `core` option itself — an unknown key is ignored silently, and a
 *   renamed one would leave `parse` on its default core, the native one. The core's
 *   `wasm` is a loader function the core calls on its first parse and only when it
 *   takes the wasm path, so a parse through the row's options must have called it.
 *   Public API only.
 */
function assert_engine(
	parser: YukuModule,
	pinned: YukuParseOptions,
	binding: YukuBinding,
	wasm_loads: () => number
): void {
	const file = parser.parse('let x;', pinned) as YukuParseResult & {
		_core?: { native?: unknown };
	};
	if (binding === 'yuku') {
		if (file._core?.native == null) {
			throw new Error(
				`${binding}: the native core did not load — \`parse\` fell back to its inlined ` +
					`WebAssembly core (or yuku renamed the internals this check reads), so the row ` +
					`would time the wasm engine under the native label`
			);
		}
	} else if (wasm_loads() === 0) {
		throw new Error(
			`${binding}: option 'core' did not land — a parse handed the WebAssembly core never ` +
				`loaded it, so the row would time the native engine under a wasm label (upstream rename?)`
		);
	}
}

/**
 * yuku on either of its two cores — the N-API row (the same binding mechanism
 * `oxc-parser` uses, under all three runtimes) or the WASM row.
 *
 * Supports:
 * - Parse: TypeScript, JS (NOT Svelte, NOT CSS)
 * - Format: None (this wrapper times no formatter; yuku's printer is not a formatter row)
 */
export class YukuImplementation extends BaseImplementation {
	/**
	 * Which of the two cores this instance drives — the core it loads, the version
	 * it reports, and the label its errors carry. A wrapper-local
	 * selector, not a shared identity: no impl declares a name to the harness,
	 * which keys everything on the ROW names `get_benchmark_tasks` registers.
	 */
	readonly name: YukuBinding;
	readonly versions: YukuVersions;
	private _parser: YukuModule | null = null;
	/** The row's pinned options — `PARSE_OPTIONS`, plus the wasm row's `core`. */
	private _options: YukuParseOptions = PARSE_OPTIONS;

	readonly parse_languages: ReadonlyArray<Language> = ['typescript'];
	/** No formatter row. */
	readonly format_languages: ReadonlyArray<Language> = [];

	constructor(name: YukuBinding, versions: YukuVersions) {
		super();
		this.name = name;
		this.versions = versions;
	}

	/**
	 * The version of the package that carries THIS row's engine: `yuku` (which pins its
	 * platform addons exactly) or `@yuku-toolchain/wasm`. Upstream releases them
	 * together, but each is reported from its own package so a skewed local install
	 * is visible in the report rather than implied.
	 */
	get version(): string {
		return this.name === 'yuku' ? this.versions.yuku : this.versions.wasm;
	}

	async init(): Promise<void> {
		const parser = (await import('yuku')) as unknown as YukuModule;
		let options = PARSE_OPTIONS;
		let loads = 0;
		if (this.name === 'yuku-wasm') {
			const wasm_path = createRequire(import.meta.url).resolve(YUKU_WASM_SPECIFIER);
			const module = await WebAssembly.compile(await readFile(wasm_path));
			const core = new parser.Core({
				wasm: () => {
					loads++;
					return module;
				}
			});
			options = { ...PARSE_OPTIONS, core };
		}
		assert_engine(parser, options, this.name, () => loads);
		assert_options_land(parser, options, this.name);
		this._parser = parser;
		this._options = options;
		// The option probes above read the raw module's diagnostics; this asks the ROW's
		// call, which is where an error-tolerant parser's diagnostics become the throw
		// the harness counts — see `lib/reject_probe.ts`.
		// At every goal: an explicit one builds a second options bag (`parse_yuku`).
		assert_parser_rejects_invalid(this.name, this.parse_languages, (s, l, goal) =>
			this.parse(s, l, goal)
		);
		assert_js_mode_swings(this.name, (s, js) => this.parse(s, 'typescript', undefined, js));
		// At each goal and each language mode, as the row is called.
		for (const goal of ['module', 'script'] as const) {
			for (const js of [false, true]) {
				assert_semantic_pass_swings(
					this.name,
					(s) => this.parse(s, 'typescript', goal, js),
					(s) => this.parse_semantic(s, 'typescript', goal, js)
				);
			}
		}
	}

	parse(source: string, language: Language, goal?: ParseGoal, js?: boolean): unknown {
		if (!this._parser) throw new Error(`${this.name} not initialized`);
		if (!this.supports_parse_language(language)) {
			throw new Error(`${this.name} does not support ${language}`);
		}
		return parse_yuku(this._parser, with_lang(this._options, js), source, goal);
	}

	/**
	 * `parse` with yuku's opt-in semantic pass on (`semanticErrors`), which refuses the early
	 * errors the parser alone leaves — the conformance-only `yuku+semantic` row.
	 */
	parse_semantic(source: string, language: Language, goal?: ParseGoal, js?: boolean): unknown {
		if (!this._parser) throw new Error(`${this.name} not initialized`);
		if (!this.supports_parse_language(language)) {
			throw new Error(`${this.name} does not support ${language}`);
		}
		const options = { ...with_lang(this._options, js), semanticErrors: true };
		return parse_yuku(this._parser, options, source, goal);
	}

	/**
	 * `parse()` with the row's options and nothing read from its result: the Zig parse and the
	 * buffer it hands over, the tree left unbuilt. No row's call (`parse_yuku` says why);
	 * `transfer_split.ts` times it beside `parse`, as the part of the row that isn't the decode.
	 */
	parse_unread(source: string): unknown {
		if (!this._parser) throw new Error(`${this.name} not initialized`);
		return this._parser.parse(source, this._options);
	}

	format(_source: string, _language: Language): string {
		throw new Error('yuku has no formatter row');
	}

	dispose(): void {
		this._parser = null;
		this._options = PARSE_OPTIONS;
	}
}
