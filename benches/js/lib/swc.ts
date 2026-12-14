/**
 * swc implementation wrapper (`@swc/core`, N-API)
 *
 * The most widely deployed Rust TypeScript/JS parser, and the one alternative
 * engine the `parse/typescript` group was missing while carrying two bindings each
 * of oxc and yuku. Parse-only: swc is a whole compiler, but nothing else here is
 * comparable work (its formatter does not exist; its transforms are a different
 * job than formatting).
 *
 * **Not payload-matched — its AST is its own dialect.** Root is `Module` (not
 * `Program`), positions ride a `span` rather than `loc`/`range`, and node kinds are
 * `Ts`-prefixed (`TsTypeAliasDeclaration`, `TsFunctionType`). So it belongs with
 * the oxc-class disclosure: a ratio against tsv's parse row compares two
 * different products, not two spellings of one. Unlike oxc/yuku it is NOT
 * span-only-padded either, so it is not an opponent for the span-only curated lines.
 *
 * Two properties decide how it must be driven:
 *
 * - **Config must LAND.** swc defaults `decorators: false` in its TS config, and
 *   silently — a decorated class then fails with a bare "Expression expected"
 *   that reads as a parser limitation. That alone produced a phantom rejection on
 *   real corpus code (`fuz_code`'s `sample_complex.ts`, `@some_decorator` on a
 *   class). `init()` asserts the option takes effect by parsing a decorator, the
 *   same "prove the config landed" discipline `lib/dprint.ts` applies to its
 *   config diagnostics.
 * - **It THROWS on invalid input**, which is the clean case — no correction needed
 *   like yuku's error-tolerance (never throws, returns diagnostics) or tsc's
 *   error recovery (`parseDiagnostics.length === 0`). An accept here is an accept.
 *
 * **Goal axis** (the conformance surface's test262 files declare one): swc spells
 * it `isModule`, not `script`. `isModule: false` accepts a bare `await` as an
 * identifier and rejects `import`; the default does the reverse — verified in both
 * directions, so the flag genuinely varies the goal rather than merely being
 * accepted. Without this a script-goal `await`-identifier test would be scored as
 * a module-goal failure (the same trap documented for the other parsers in
 * docs/benchmarks.md §Fairness caveats).
 *
 * **JS files are read at `syntax: 'ecmascript'` on the conformance surface**
 * (`SourceFile.js`). swc's TypeScript grammar rejects the `with` statement outright at
 * every `isModule` setting, where a sloppy script may hold one, so reading test262 as
 * TypeScript charged this row for valid JS. That syntax has opt-ins of its own for what
 * the TypeScript one always reads (`using`, auto-accessors, a decorator ahead of
 * `export`); all are on, so the mode takes nothing away. The perf corpus is read as
 * TypeScript throughout.
 *
 * The real-corpus files it rejects are catalogued in `lib/perf_omit.ts`; all are
 * `.d.ts` files already tolerated there for other tools.
 */

import { createRequire } from 'node:module';
import { BaseImplementation, type Language, type ParseGoal } from './types.ts';
import { assert_js_mode_swings, assert_parser_rejects_invalid } from './reject_probe.ts';
import type { SwcVersions } from './versions.ts';

interface SwcParseOptions {
	syntax: 'typescript' | 'ecmascript';
	target: string;
	decorators: boolean;
	/** The `ecmascript` syntax's opt-ins for what its `typescript` one always reads. */
	decoratorsBeforeExport?: boolean;
	autoAccessors?: boolean;
	explicitResourceManagement?: boolean;
	isModule: boolean;
}

interface SwcModule {
	parseSync: (source: string, options: SwcParseOptions) => { type: string };
}

/**
 * swc's parser.
 *
 * Supports:
 * - Parse: TypeScript, JS
 * - Format: unsupported — swc ships no formatter.
 */
export class SwcImplementation extends BaseImplementation {
	readonly versions: SwcVersions;
	private _swc: SwcModule | null = null;

	readonly parse_languages: ReadonlyArray<Language> = ['typescript'];
	/** swc has no formatter. */
	readonly format_languages: ReadonlyArray<Language> = [];

	constructor(versions: SwcVersions) {
		super();
		this.versions = versions;
	}

	// deno-lint-ignore require-await
	async init(): Promise<void> {
		// `require` for the same reason as lib/rsvelte_parse.ts — a CJS entry resolving
		// a platform-specific `.node`, whose ESM-namespace shape the three runtimes
		// don't agree on. Loading here rather than statically is what makes a missing
		// platform binding a skipped impl instead of a dead registry.
		const require = createRequire(import.meta.url);
		const swc = require('@swc/core') as SwcModule;
		if (typeof swc.parseSync !== 'function') {
			throw new Error('@swc/core exposes no parseSync()');
		}

		// Assert `decorators: true` actually reaches the parser. swc accepts unknown
		// option keys silently, so a renamed key in a future version would leave
		// decorators off and turn every decorated file into a fabricated rejection —
		// scoring tsv's corpus against a misconfigured opponent.
		swc.parseSync('@dec class C {}', this._options('module'));

		// Assert the GOAL axis still swings, in both directions — the same silent-key
		// hazard, on the option that decides how the conformance surface SCORES this
		// row. At script goal `await` is an ordinary identifier and `import` is an
		// error; at module goal the reverse. An inert `isModule` (which is what
		// `script: true` already is here) would mark every script-goal test262 file a
		// module-goal failure and read as a parser gap.
		const accepts = (source: string, goal: ParseGoal): boolean => {
			try {
				swc.parseSync(source, this._options(goal));
				return true;
			} catch {
				return false;
			}
		};
		if (
			!accepts('var await = 1;', 'script') ||
			accepts('var await = 1;', 'module') ||
			accepts('import x from "y";', 'script') ||
			!accepts('import x from "y";', 'module')
		) {
			throw new Error("swc's `isModule` no longer selects the parse goal");
		}

		this._swc = swc;
		assert_js_mode_swings('swc', (s, js) => this.parse(s, 'typescript', undefined, js));
		// the JS syntax's own opt-ins, silently ignored if renamed
		for (const [option, source] of [
			['explicitResourceManagement', '{ using a = b; }'],
			['autoAccessors', 'class C { accessor a = 1; }'],
			['decoratorsBeforeExport', '@dec export class C {}']
		]) {
			try {
				this.parse(source, 'typescript', 'module', true);
			} catch {
				throw new Error(`swc's \`${option}\` did not land in its \`ecmascript\` syntax`);
			}
		}
		// The goal probe above shows swc can throw; this shows a plain SYNTAX error
		// still does, at every goal, through the call the timed row makes — a throw is
		// this row's only rejection signal (`lib/reject_probe.ts`).
		assert_parser_rejects_invalid('swc', this.parse_languages, (s, l, goal) =>
			this.parse(s, l, goal)
		);
	}

	/** The options per goal and mode — see the module doc for the JS half. */
	private _options(goal: ParseGoal, js = false): SwcParseOptions {
		return {
			syntax: js ? 'ecmascript' : 'typescript',
			...(js
				? { decoratorsBeforeExport: true, autoAccessors: true, explicitResourceManagement: true }
				: {}),
			target: 'esnext',
			decorators: true,
			// `isModule` is the goal switch (`script: true` is NOT it — verified
			// inert). See the module doc.
			isModule: goal !== 'script'
		};
	}

	parse(source: string, language: Language, goal: ParseGoal = 'module', js?: boolean): unknown {
		if (!this._swc) throw new Error('swc not initialized');
		if (!this.supports_parse_language(language)) {
			throw new Error(`swc does not support ${language}`);
		}
		// The corpus folds `.js` into the `typescript` Language, so a file is parsed as
		// TypeScript — the same synthetic treatment lib/dprint.ts and lib/biome.ts give the
		// language — unless the conformance surface marks it JS.
		return this._swc.parseSync(source, this._options(goal, js));
	}

	dispose(): void {
		this._swc = null;
	}
}
