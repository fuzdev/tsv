/**
 * OXC implementation wrappers (oxc-parser + oxfmt)
 *
 * oxc-parser: Fast TypeScript/JS parser
 * oxfmt: Fast TypeScript/JS/CSS/Svelte formatter (Svelte is experimental as of 0.49)
 */

import {
	BaseImplementation,
	type InitScope,
	type Language,
	LANGUAGE_EXTENSIONS,
	LANGUAGES,
	type ParseGoal
} from './types.ts';
import type { OxcVersions } from './versions.ts';
import { assert_format_config_landed, FORMAT_CONFIG_PROBES } from './format_config_probe.ts';
import {
	assert_js_mode_swings,
	assert_parse_goal_swings,
	assert_parser_rejects_invalid,
	assert_semantic_pass_swings,
	assert_tool_rejects_invalid_async,
	INVALID_SOURCES,
	surface_embedded_format_errors
} from './reject_probe.ts';

/**
 * One entry of an oxc `errors` array — the two fields this wrapper reads.
 *
 * oxc's diagnostics carry a SEVERITY (`Error` | `Warning` | `Advice`), which is
 * what `oxc_fatal_errors` below exists to read.
 */
export interface OxcDiagnostic {
	severity?: string;
	message?: string;
}

/** oxc-parser's parse options (the subset the bench sets) */
interface OxcParseOptions {
	sourceType?: ParseGoal;
	/** Runs oxc's semantic pass after the parse, which reports the early errors the parser leaves. */
	showSemanticErrors?: boolean;
}

/** oxc-parser module types */
interface OxcParserModule {
	parseSync: (
		filename: string,
		source: string,
		options?: OxcParseOptions
	) => { program: unknown; errors: OxcDiagnostic[] };
}

/** oxfmt module types (the subset of oxfmt's real option surface the bench sets) */
interface OxfmtFormatOptions {
	useTabs?: boolean;
	printWidth?: number;
	singleQuote?: boolean;
	trailingComma?: 'all' | 'es5' | 'none';
	/** Enable experimental Svelte support — `{}` accepts defaults. */
	svelte?: boolean | Record<string, unknown>;
}

interface OxfmtModule {
	format: (
		filename: string,
		source: string,
		options?: OxfmtFormatOptions
	) => Promise<{ code: string; errors: OxcDiagnostic[] }>;
}

/**
 * oxc severities that are NOT a rejection.
 *
 * Stated as the non-fatal set rather than as the fatal one, and the polarity is the
 * whole point: an allowlist of `'Error'` would turn an upstream RENAME of that
 * value into a row that accepts every file and publishes a fabricated 100%
 * coverage — the same shape as the WASI binding's consume-once `errors` getter
 * (benches/js/CLAUDE.md §Known Issues). Under this spelling an unrecognized
 * severity counts as a rejection, which is what the wrapper did before it filtered
 * at all, so the dangerous direction is unreachable by construction and the init
 * probe below only has to catch the conservative one.
 */
const OXC_NON_FATAL_SEVERITIES: ReadonlySet<string> = new Set(['Warning', 'Advice']);

/**
 * The `parseSync` options per goal, shared by both bindings and built once (the
 * parse rows take one per call). Every call passes one: with no `sourceType`, oxc
 * infers the goal from the file name and content, reading an import-free `file.ts`
 * as a script — every other row parses an untagged file as a module.
 */
export const OXC_GOAL_OPTIONS: Readonly<Record<ParseGoal, { sourceType: ParseGoal }>> = {
	module: { sourceType: 'module' },
	script: { sourceType: 'script' }
};

/** The file name that selects oxc's grammar: it reads the extension, so a JS file needs its own. */
export const oxc_filename = (language: Language, js = false): string =>
	`file${js ? '.js' : LANGUAGE_EXTENSIONS[language]}`;

/** `OXC_GOAL_OPTIONS` with oxc's opt-in semantic pass on, for the `oxc-parser+semantic` row. */
const OXC_SEMANTIC_GOAL_OPTIONS: Readonly<Record<ParseGoal, OxcParseOptions>> = {
	module: { ...OXC_GOAL_OPTIONS.module, showSemanticErrors: true },
	script: { ...OXC_GOAL_OPTIONS.script, showSemanticErrors: true }
};

/**
 * The entries of an oxc `errors` array that mean the tool REJECTED its input.
 *
 * Counting the array's LENGTH instead scores a merely warned-about file as a
 * rejection — under-reporting oxc's coverage and, in the bench's default
 * intersection mode, dropping that file out of the set every row in the group is
 * timed on. `lib/yuku.ts` filters its diagnostics for exactly this reason
 * ("treating a warning/hint as a failure would under-report coverage"); this is
 * that rule for oxc, in ONE place for both bindings and both operations, on the
 * same argument that gives yuku's two bindings one wrapper class.
 *
 * Measured when it was written: across 52,106 conformance-corpus files (test262,
 * the tsc corpus, prettier's ts+js suites) every diagnostic oxc produced was
 * `Error`, so this moves no published number today. It makes the accept definition
 * correct rather than accidentally correct.
 *
 * ⚠️ Read the array ONCE into a local before calling — on the WASI binding
 * `result.errors` is a consume-once getter (`lib/oxc_wasm.ts`).
 */
export function oxc_fatal_errors(
	errors: ReadonlyArray<OxcDiagnostic> | undefined
): OxcDiagnostic[] {
	if (!errors) return [];
	return errors.filter(
		(e) => e.severity === undefined || !OXC_NON_FATAL_SEVERITIES.has(e.severity)
	);
}

/**
 * Assert `parser` still reports a genuine syntax error as FATAL, failing the impl
 * loudly when it doesn't.
 *
 * The counterpart to the polarity argument above: that spelling makes a *fabricated
 * accept* unreachable through a renamed severity, but it cannot see oxc moving
 * parse errors themselves onto a non-fatal severity — after which every file would
 * read as parsed. oxc reports nothing about its own diagnostic vocabulary, so the
 * check is behavioral, like `lib/swc.ts`'s decorator probe and `lib/yuku.ts`'s
 * option probes.
 *
 * Takes the MODULE rather than a detached `parseSync`, so the call keeps its
 * receiver on either binding.
 *
 * @param parser - the binding to probe
 * @param binding - the row-facing name, so the throw names which one failed
 */
export function assert_oxc_rejects_invalid(
	parser: Pick<OxcParserModule, 'parseSync'>,
	binding: string
): void {
	const result = parser.parseSync('file.ts', INVALID_SOURCES.typescript);
	if (oxc_fatal_errors(result.errors).length > 0) return;
	throw new Error(
		`${binding}: an invalid source produced no fatal diagnostic — oxc's severity vocabulary has ` +
			`moved, so every file would count as parsed and this row's coverage would be fabricated. ` +
			`See \`oxc_fatal_errors\` in lib/oxc.ts.`
	);
}

/**
 * The pinned layout targets, hoisted out of the per-call path: the timed loop
 * formats one file per call, so building a fresh options object per call is
 * harness-side allocation charged to this row.
 *
 * Matching prettier/tsv (printWidth 100, tabs, single quotes, no trailing commas)
 * is what makes every format row do the same layout work. oxfmt's own printWidth
 * default is already 100 — pinned anyway so a future default change can't silently
 * skew the rows; singleQuote (default false), useTabs and trailingComma differ for
 * real. `init` proves the three that differ LAND, because oxfmt ignores an
 * unrecognized option key silently; a behavioral probe cannot falsify printWidth
 * here precisely because 100 is already the default, which is also why it stays
 * pinned — that assertion still sees a changed default (`lib/format_config_probe.ts`).
 *
 * Frozen, and `svelte` gets its own bag rather than a mutated copy: the shared
 * object outlives the call now, so the `options.svelte = {}` this replaced would
 * have leaked the experimental path into every later language.
 */
const OXFMT_OPTIONS: Readonly<OxfmtFormatOptions> = Object.freeze({
	useTabs: true,
	printWidth: 100,
	singleQuote: true,
	trailingComma: 'none'
});

/** `OXFMT_OPTIONS` plus the key gating oxfmt's experimental `.svelte` handling. */
const OXFMT_SVELTE_OPTIONS: Readonly<OxfmtFormatOptions> = Object.freeze({
	...OXFMT_OPTIONS,
	svelte: {}
});

/**
 * OXC implementation using oxc-parser and oxfmt.
 *
 * Supports:
 * - Parse: TypeScript, JS (NOT Svelte, NOT CSS)
 * - Format: TypeScript, JS, CSS, Svelte (Svelte is experimental, expect partial coverage)
 */
export class OxcImplementation extends BaseImplementation {
	readonly versions: OxcVersions;
	private _parser: OxcParserModule | null = null;
	private _formatter: OxfmtModule | null = null;

	constructor(versions: OxcVersions) {
		super();
		this.versions = versions;
	}

	/**
	 * Load both tools and prove them — or, with a `scope` (a timed row's own
	 * process), only the tool that row calls: oxc-parser for a parse row, oxfmt for a
	 * format row, probed on that row's language alone. Two packages behind one slot,
	 * and a row's process holds nothing its row does not run (`InitScope`).
	 */
	async init(scope?: InitScope): Promise<void> {
		// oxfmt's svelte path is a bundled prettier-plugin-svelte, with the same
		// echo-the-block-verbatim fallback — see `lib/reject_probe.ts`. Set here as
		// well as in `lib/canonical.ts` so this impl does not depend on init order.
		surface_embedded_format_errors();

		const parses = scope === undefined || scope.operation === 'parse';
		const formats = scope === undefined || scope.operation === 'format';
		const format_languages: ReadonlyArray<Language> =
			scope === undefined ? this.format_languages : [scope.language];

		const [parser_mod, formatter_mod] = await Promise.all([
			parses ? import('oxc-parser') : null,
			formats ? import('oxfmt') : null
		]);

		this._parser = parser_mod as OxcParserModule | null;
		this._formatter = formatter_mod as OxfmtModule | null;

		// Neither half of this impl reports a broken assumption on its own: oxc says
		// nothing about its diagnostic vocabulary, and oxfmt accepts an unrecognized
		// option key silently. Both are consumed through a cast, so prove them.
		//
		// ⚠️ One impl, two tools: either probe failing takes BOTH halves' rows down
		// (the parse rows and the format rows), since the registry's unit of absence
		// is the impl, not the row. Over-broad, and deliberately so — the alternative
		// is a second registry entry per binding — and disclosed rather than silent:
		// `unavailable[].rows` names every row the failure removed.
		if (this._parser) {
			assert_oxc_rejects_invalid(this._parser, 'oxc-parser');
			// That reads the raw module, so it names a moved vocabulary precisely — and proves
			// nothing about THIS wrapper turning the diagnostics into a throw. Ask the row's
			// own call too, at every goal it is handed (`lib/reject_probe.ts`).
			assert_parser_rejects_invalid('oxc-parser', this.parse_languages, (s, l, goal) =>
				this.parse(s, l, goal)
			);
			// oxc ignores an unknown `sourceType` silently, and infers a goal when none lands.
			assert_parse_goal_swings('oxc-parser', (s, goal) => this.parse(s, 'typescript', goal));
			assert_js_mode_swings('oxc-parser', (s, js) => this.parse(s, 'typescript', undefined, js));
			// At each goal and each language mode: every one is its own options bag.
			for (const goal of ['module', 'script'] as const) {
				for (const js of [false, true]) {
					assert_semantic_pass_swings(
						'oxc-parser',
						(s) => this.parse(s, 'typescript', goal, js),
						(s) => this.parse_semantic(s, 'typescript', goal, js)
					);
				}
			}
		}
		if (!formats) return;
		// Per LANGUAGE, and through `format_async` rather than the raw module call:
		// one options bag drives all three here (unlike biome's per-language sections),
		// so the extra two are corroboration — but they run the exact call the timed
		// row makes, which grades oxfmt's own diagnostics through `oxc_fatal_errors`,
		// and the svelte pass is the standing proof that the pins reach oxfmt's
		// bundled-prettier fallback (docs/benchmarks.md §Fairness caveats asserts it).
		for (const language of format_languages) {
			assert_format_config_landed(
				'oxfmt',
				language,
				await this.format_async(FORMAT_CONFIG_PROBES[language], language)
			);
			// And the FORMAT half's rejection surface, per language, since it is two
			// engines behind one call: the native formatter (ts, css) and the
			// bundled-prettier svelte fallback, whose throws oxfmt catches into the same
			// `errors` — an embedded block's only because `surface_embedded_format_errors`
			// stops the plugin echoing it back. Neither is covered by the parser probe
			// above — see `lib/reject_probe.ts`.
			await assert_tool_rejects_invalid_async('oxfmt', 'format_async', language, (source) =>
				this.format_async(source, language)
			);
		}
	}

	readonly parse_languages: ReadonlyArray<Language> = ['typescript'];
	readonly format_languages = LANGUAGES;

	parse(source: string, language: Language, goal?: ParseGoal, js?: boolean): unknown {
		return this.parse_with(source, language, OXC_GOAL_OPTIONS[goal ?? 'module'], js);
	}

	/**
	 * `parse` with oxc's opt-in semantic pass on (`showSemanticErrors`), which refuses the early
	 * errors the parser alone leaves — the conformance-only `oxc-parser+semantic` row.
	 */
	parse_semantic(source: string, language: Language, goal?: ParseGoal, js?: boolean): unknown {
		return this.parse_with(source, language, OXC_SEMANTIC_GOAL_OPTIONS[goal ?? 'module'], js);
	}

	private parse_with(
		source: string,
		language: Language,
		options: OxcParseOptions,
		js?: boolean
	): unknown {
		if (!this._parser) throw new Error('OXC parser not initialized');
		if (!this.supports_parse_language(language)) {
			throw new Error(`OXC parser does not support ${language}`);
		}

		// `options` ALWAYS carries a goal: left unset, oxc infers it from the file name and reads an
		// import-free `file.ts` as a SCRIPT, where every other row parses an untagged
		// file as a module (`assert_parse_goal_swings`).
		const result = this._parser.parseSync(oxc_filename(language, js), source, options);

		// Read `errors` once into a local: the WASI sibling's getter is consume-once
		// (see oxc_wasm.ts / benches/js/CLAUDE.md §Known Issues); the native package
		// caches today, but the single-read form costs nothing and can't rot. Only
		// FATAL entries are a rejection — see `oxc_fatal_errors`.
		const errors = oxc_fatal_errors(result.errors);
		if (errors.length > 0) {
			throw new Error(`Parse errors: ${JSON.stringify(errors)}`);
		}

		// Accessing `.program` runs the package's `wrap()` getter, which `JSON.parse`s
		// the Rust-serialized AST — a full eager materialization (matching
		// tsv's default parse row in tier — the whole tree, eagerly, though tsv crosses
		// as the binary tape — and span-only like it). There is deliberately
		// no lazy variant: oxc's `experimentalLazy` raw transfer builds a node's object only
		// when it is read, so it hands over no tree to time against the other rows. See `docs/benchmarks.md` §Fairness caveats.
		return result.program;
	}

	format(_source: string, _language: Language): string {
		// oxfmt is async, so we can't implement sync format
		throw new Error('OXC formatter is async-only, use format_async');
	}

	async format_async(source: string, language: Language): Promise<string> {
		if (!this._formatter) throw new Error('OXC formatter not initialized');
		if (!this.supports_format_language(language)) {
			throw new Error(`OXC formatter does not support ${language}`);
		}

		// The pinned layout targets (see `OXFMT_OPTIONS`). oxfmt gates .svelte handling
		// behind the `svelte` config key (experimental as of 0.49), which is the only
		// per-language difference, so it has its own hoisted bag.
		const options = language === 'svelte' ? OXFMT_SVELTE_OPTIONS : OXFMT_OPTIONS;

		const result = await this._formatter.format(
			`file${LANGUAGE_EXTENSIONS[language]}`,
			source,
			options
		);

		// Only FATAL diagnostics are a refusal to format — a warned-about file oxfmt
		// still formatted must not read as a skip. See `oxc_fatal_errors`.
		const errors = oxc_fatal_errors(result.errors);
		if (errors.length > 0) {
			throw new Error(`Format errors: ${JSON.stringify(errors)}`);
		}

		return result.code;
	}

	dispose(): void {
		this._parser = null;
		this._formatter = null;
	}
}
