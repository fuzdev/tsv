/**
 * Shared types for benchmark infrastructure, plus the small `BaseImplementation`
 * every impl wrapper extends (the one piece of behavior all of them had verbatim).
 */

/** Logger function type */
export type Logger = (...args: unknown[]) => void;

/** Supported source file languages */
export type Language = 'svelte' | 'typescript' | 'css';

/** All supported languages as an array */
export const LANGUAGES: Language[] = ['svelte', 'typescript', 'css'];

/** File extensions for each language */
export const LANGUAGE_EXTENSIONS: Record<Language, string> = {
	svelte: '.svelte',
	typescript: '.ts',
	css: '.css'
};

/** Prettier parser names for each language */
export const LANGUAGE_PRETTIER_PARSERS: Record<Language, string> = {
	svelte: 'svelte',
	typescript: 'typescript',
	css: 'css'
};

/**
 * The canonical PARSER's row name per language — the oracle every parse row is
 * measured against, and the per-group table's baseline. CSS shares svelte's entry
 * because the oracle there is svelte's own `parseCss`.
 *
 * Here rather than beside either consumer: `lib/implementations.ts` registers the
 * row under this name and `lib/report.ts` looks the row up by it, and those two
 * cannot import from each other (implementations.ts already `import type`s report
 * types, so a value import back would close a runtime cycle). As two spellings
 * they were a rename away from the report silently failing to find the baseline
 * row it names.
 */
export const CANONICAL_PARSER_ROWS: Record<Language, string> = {
	svelte: 'svelte/compiler',
	typescript: 'acorn-typescript',
	css: 'svelte/compiler'
};

/** The canonical FORMATTER's row name — one tool for every language. */
export const CANONICAL_FORMATTER_ROW = 'prettier';

/**
 * The TypeScript/JS parse goal (`sourceType`). Only test262 fixtures carry a
 * non-default goal — a `flags: [module]` test is `module`, everything else is a
 * SLOPPY `script`: `await` is an ordinary identifier, top-level `import`/`export`
 * are errors, and `with` / legacy octal literals / legacy string escapes parse
 * (strict only via the file's own `"use strict"` prologue). Every other corpus is
 * module (Svelte `<script>` and real TS), so `SourceFile.goal` is left undefined
 * there and treated as `module` — except in Prettier's JS and TypeScript
 * suites, read at their runner's goal (`SourceFile.goal_fallback`). Threaded ONLY
 * through the conformance-coverage preflight so that corpus scores each tool on
 * the goal test262 declares — see
 * `docs/benchmarks.md` §Fairness caveats (Conformance-surface semantics).
 */
export type ParseGoal = 'script' | 'module';

/**
 * The goal to hand a tsv binding for `language`, or `undefined` to withhold it.
 *
 * The goal is TypeScript's alone: all three tsv bindings REJECT a set goal on a
 * language that has none (`tsv_ffi`'s `ffi_source_type`, `tsv_napi`'s `napi_source_type`,
 * `tsv_wasm`'s `wasm_source_type`), rather than ignoring it — a caller must not be
 * able to believe it selected a goal that was silently dropped — and the packages'
 * facade refuses it the same way. So it is withheld for svelte/css.
 *
 * ONE function for every caller (`TsvBinding`, the three wrappers' shared base, and
 * the loc-wire client) rather than a copy each, on the rule
 * `lib/reject_probe.ts` follows: a second spelling of the same question is free
 * to drift into asking a different one. Only test262 files carry a goal at all
 * and those are TS, so this never fires in practice — it is here so the callers
 * cannot come to disagree about a question they all ask.
 *
 * It answers for the PARSE rows only. The format rows name no source type at all
 * — the shipped default, which each binding reads as the module grammar retried as
 * a script (`tsv_ffi`'s unspecified code `2`, an omitted `sourceType` key on the
 * other two).
 */
export const goal_for = (language: Language, goal?: ParseGoal): ParseGoal | undefined =>
	language === 'typescript' ? goal : undefined;

/** The language tsv reads a source in, as its `dialect` option spells it. */
export type Dialect = 'js' | 'ts';

/**
 * The dialect to hand tsv for a call on `language`: `dialect` for TypeScript, and `undefined`
 * for Svelte and CSS, which refuse one, as `goal_for` does for the goal.
 */
export const dialect_for = (language: Language, dialect?: Dialect): Dialect | undefined =>
	language === 'typescript' ? dialect : undefined;

/** A source file loaded into memory for benchmarking. */
export interface SourceFile {
	/** Absolute path to the file */
	path: string;
	/** File content (pre-loaded) */
	content: string;
	/** Detected language based on extension */
	language: Language;
	/**
	 * UTF-8 size — the denominator of every MB/s figure, so it must be BYTES and
	 * not `content.length` (UTF-16 code units, which under-counts every non-ASCII
	 * file). Measured with `Buffer.byteLength`, which computes the length without
	 * materializing the encoded copy a `TextEncoder().encode(…).length` would
	 * allocate for each of the corpus's thousands of files.
	 */
	bytes: number;
	/**
	 * Which corpus entry (`corpus_entries`) this file came from (its `path`/`files_from`,
	 * project-root-relative) — the key the conformance report's per-source coverage
	 * breakdown groups by, so an entry whose reading is special (the tsc corpus,
	 * where `tsc` is the oracle rather than a competitor) can be read on its own
	 * instead of averaged into the group. Set by `CorpusLoader`; undefined for a
	 * `DirectoryLoader` single-repo run.
	 */
	source?: string;
	/**
	 * The declared parse goal (undefined = `module`): test262's per-test goal, or
	 * the goal a Prettier fixture's extension names (`.mjs`, `.cts`, …). The
	 * conformance preflight parses each tool at this goal so a script-goal
	 * `await`-identifier test isn't scored as a failure against a module parse.
	 */
	goal?: ParseGoal;
	/**
	 * The file is JS by its extension, so a parser with a JS mode reads it in that
	 * mode. Set on the conformance surface alone (`is_js_path`), where JS read as TypeScript
	 * is a wrong verdict: a TypeScript mode refuses valid JS (`with`, a `var` sharing a
	 * function's name under a semantic pass). The perf surface reads every file as TypeScript,
	 * so each timed row does one kind of work.
	 */
	js?: boolean;
	/**
	 * The file's suite declares no goal and its own runner tries both: parse at
	 * `module`, and on a rejection retry at `script`, counting the file accepted if
	 * either parse is. Set on the TypeScript files of Prettier's JS and TypeScript
	 * suites that no extension settles (`ConformanceReading.runner_goal`):
	 * Prettier's acorn/espree/meriyah/oxc and typescript/oxc-ts parsers try
	 * `sourceType: "module"` then `"commonjs"` (babel reads module-only, under
	 * lenient options), so the verdicts its specs record presume a fallback. Script,
	 * the goal every goal-taking parser here offers, approximates CommonJS (which
	 * also admits a top-level `return`) — and without it a sloppy-only fixture
	 * (`with`, a legacy octal, `let` as a name) would count against every
	 * goal-taking parser while `tsc`, which has no goal input, accepts it.
	 *
	 * Read by the conformance preflight alone. A tool the goal does not reach
	 * re-runs the same parse and rejects again, so the retry can only add files a
	 * goal-taking parser accepts at Script; each per-source cell reports how many
	 * (`SourceCoverageCell.script_only`), so a module-goal-only shortfall the
	 * fallback covers stays visible rather than absorbed.
	 */
	goal_fallback?: boolean;
}

/**
 * The one row a process is about to time, handed to `init` so an impl that fronts
 * several engines loads only the one that row runs.
 *
 * A timed row is measured in a process of its own (`bench_row.ts`) so that no other
 * engine's code, type feedback or allocation shares its heap — and an impl whose
 * `init` loads or probes more than its row needs would put the confound straight
 * back. `canonical` (prettier, svelte/compiler and acorn) and `oxc` (oxc-parser and
 * oxfmt) load only what the row calls; tsv's three bindings (`TsvBinding.probe`) load
 * one engine but probe only the row's own call (`call`) on its language, and biome
 * only its language, since every other export they probe goes through the same call
 * sites first. The rest
 * ignore it — one call per engine, except rsvelte-parse, which probes both of its
 * option rows over the one native `parse`. Without a scope `init` loads and probes
 * everything, which is what pre-flight and every gate want.
 */
export interface InitScope {
	operation: 'parse' | 'format';
	language: Language;
	/**
	 * For a tsv row, the one binding call it times (`BenchmarkTask.binding_call`):
	 * the default parse and `{locations: true}` share the facade's `parse_<lang>`, so
	 * the operation alone would still probe the row's call site with the other's
	 * options first. Absent for every other row.
	 */
	call?: BindingCall;
}

/** One of a tsv binding's published calls — the one a tsv row times (`InitScope.call`). */
export type BindingCall = 'parse' | 'parse_with_locations' | 'parse_internal' | 'format';

/** Common interface for parser/formatter implementations */
export interface TsvImplementation {
	/**
	 * Initialize the implementation (load WASM, open FFI library, etc.). `scope`
	 * narrows a multi-engine impl to the one row about to be timed — see `InitScope`.
	 */
	init(scope?: InitScope): Promise<void>;

	/** Check if parsing is supported for this language */
	supports_parse_language(language: Language): boolean;

	/** Check if formatting is supported for this language */
	supports_format_language(language: Language): boolean;

	/**
	 * Parse source and return AST (as object or JSON string). `goal` (TS only;
	 * default `module`) selects the parse goal for the conformance surface's
	 * test262 files; ignored by tools without a goal axis. The tsv wrappers
	 * WITHHOLD it for svelte/css rather than passing it through (`goal_for`) — tsv
	 * rejects a set goal on a language that has no goal axis, so a caller cannot
	 * believe it selected one that was silently dropped.
	 */
	parse(source: string, language: Language, goal?: ParseGoal): unknown;

	/** Parse source without JSON serialization (native/wasm only, for measuring pure parse speed) */
	parse_internal?(source: string, language: Language, goal?: ParseGoal): void;

	/**
	 * Return the engine to a clean heap without a new process — for an impl whose
	 * heap a GC cannot settle. A row's process (`bench_row.ts`) calls it in the
	 * UNTIMED slots: before the warmup beside the major GC every row gets
	 * (`settle_heap`), after every warmup sweep, and between every two timed sweeps
	 * — so a row measures
	 * the engine's work rather than what its previous sweeps left behind. The impl
	 * owns the budget: it is called between EVERY two sweeps, so it must be a cheap
	 * no-op while the retained state is small and act only once that state could
	 * change a sweep's cost. Synchronous, because the between-sweeps slot is
	 * (`on_iteration`). Today only biome declares it (`lib/biome.ts`: wasm linear
	 * memory leaks per call and never shrinks, so the clean heap is a fresh
	 * instance, taken once the sweeps the live one has run grew it by more than
	 * `RESET_GROWTH_BYTES`).
	 */
	reset_heap?(): void;

	/** Format source synchronously (native, wasm) */
	format?(source: string, language: Language): string;

	/** Format source asynchronously (canonical/prettier) */
	format_async?(source: string, language: Language): Promise<string>;

	/** Clean up resources */
	dispose(): void;
}

/**
 * Shared base for every impl wrapper: language support declared as DATA rather
 * than re-implemented as a predicate pair per class.
 *
 * Each wrapper states which languages it can parse and which it can format; `[]`
 * means "none", which is how a parse-only tool (yuku, oxc's wasm binding) and a
 * format-only one (biome, dprint, rsvelte-fmt) say so. A per-class
 * `static PARSE_LANGUAGES`/`FORMAT_LANGUAGES` pair plus two one-line
 * `.includes()` methods lets the "none" case drift into two spellings — an
 * empty array in most, a hand-rolled `return false` in others — so the same fact
 * read two different ways depending on which file you opened.
 *
 * Deliberately minimal. It holds ONLY what was identical everywhere; how a binding
 * loads, what it does per call, and its fairness corrections stay in the wrapper,
 * where the differences that matter live. A wrapper needing different support
 * logic can still override the two methods.
 */
export abstract class BaseImplementation implements TsvImplementation {
	/** Languages this impl can parse; `[]` for a format-only tool. */
	abstract readonly parse_languages: ReadonlyArray<Language>;

	/** Languages this impl can format; `[]` for a parse-only tool. */
	abstract readonly format_languages: ReadonlyArray<Language>;

	supports_parse_language(language: Language): boolean {
		return this.parse_languages.includes(language);
	}

	supports_format_language(language: Language): boolean {
		return this.format_languages.includes(language);
	}

	abstract init(scope?: InitScope): Promise<void>;

	abstract parse(source: string, language: Language, goal?: ParseGoal): unknown;

	abstract dispose(): void;
}

/** Whether a path names JS rather than TypeScript (`SourceFile.js`). */
export const is_js_path = (path: string): boolean => /\.[cm]?js$/i.test(path);

/**
 * The dialect tsv's CLI reads `path` in. For an untimed comparison that names a file: a timed
 * row passes none, so every file is read as TypeScript.
 */
export const dialect_of_path = (path: string): Dialect => (is_js_path(path) ? 'js' : 'ts');
