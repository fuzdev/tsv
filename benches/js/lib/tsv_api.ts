/**
 * The tsv packages' published API over one engine — what tsv's own bench rows call.
 *
 * Every tsv npm package publishes through one hand-written facade
 * (`crates/tsv_wasm/npm/api.js` + `api_parse.js`): per call it checks the source is a
 * well-formed UTF-16 string, reads the options bag and wraps the product in a `{ok: true, …}`
 * result (a parse failure is `{ok: false, error}`). Its `parse_<lang>` takes the TAPE route:
 * the engine's raw `parse_tape_<lang>` lays the span-only wire down as the binary tape, and
 * the generated decoder (`tape_engine.js` over `tape_decode.js`) builds the tree from it
 * (`docs/tape_format.md`). A consumer's `parse_typescript(source)` pays all of that, as
 * every third-party row here pays its own package's front door, so the three tsv bindings
 * (`lib/ffi.ts`, `lib/napi.ts`, `lib/wasm.ts`) hand their flat exports to `TsvBinding.bind`
 * and time the result: the same factories, wired the way each package's `./parse` entry
 * wires them (`crates/tsv_napi/npm/parse.js`, the staged wasm `parse.js`) by one function
 * here (`publish_parse`), imported from the source the packages stage verbatim. A binding
 * that hands over no tape export fails to type-check (`TsvEngine.parse_tape` is required),
 * and the init probe (`lib/tape_probe.ts`) fails a row whose parse does not run through it.
 *
 * The C FFI ships in no npm package, so over it the facade is the one tsv WOULD
 * publish rather than one it does — taken so the `tsv` row means the published API
 * over the runtime's native binding under all three runtimes, not under two.
 *
 * `parse_internal_*` never passes through the facade in any package (it is bench-only),
 * so the `-internal` rows stay on the raw export, in each wrapper.
 *
 * What the facade costs over the flat exports is `diagnostics/facade_probe.ts`'s to
 * measure, against `TsvEngine` — which is why a binding keeps its engine reachable.
 */

import { create_format_api, PARSE_KINDS, read_failure } from '../../../crates/tsv_wasm/npm/api.js';
import { create_parse_api } from '../../../crates/tsv_wasm/npm/api_parse.js';
import { create_tape_parse } from '../../../crates/tsv_wasm/npm/tape_engine.js';
import { TsvRejection } from './divergence/panic_errors.ts';
import { assert_binding_emits_span_only, type LocationsProbeArtifact } from './locations_probe.ts';
import { assert_binding_reports_rejection } from './reject_probe.ts';
import { assert_binding_parses_through_tape, type TapeProbeEngine } from './tape_probe.ts';
import {
	BaseImplementation,
	type BindingCall,
	type Dialect,
	dialect_for,
	goal_for,
	type InitScope,
	type Language,
	LANGUAGES,
	type ParseGoal
} from './types.ts';

/**
 * A flat engine export: the source, then the optional source type and dialect — each a
 * `string` because that is what the facade declares it hands over, though it grades the value
 * first, so an engine only ever sees one of the option's two strings or none. The C FFI
 * takes each as a code, which its wrapper maps them to.
 */
export type EngineFn<T> = (source: string, source_type?: string, dialect?: string) => T;

/**
 * The failure an engine RETURNS in its product's place — a parse failure or a refusal —
 * as the WASM and N-API engines build it (`crates/tsv_wasm/npm/api.js`'s module doc). The C
 * FFI's wrapper throws instead (`lib/ffi.ts`), which every caller here reads the same way.
 */
export interface EngineFailure {
	ok: false;
	error: { kind: string; message: string; frame: string };
}

/**
 * One binding's flat exports, keyed by language and resolved once, so a timed call
 * allocates no table.
 *
 * `parse_tape` and `format` are what the facade's factories take. `parse_tape` returns the
 * tape as words (`docs/tape_format.md`) — over the WASM engine a view of its linear memory and
 * over the C FFI a view of the wrapper's result buffer, each valid only until the binding's
 * next call, which the facade's decode never outlives. `parse_json`, the span-only wire as a
 * string, is the C FFI's alone (`tsv_parse_<lang>`): the npm engines emit no JSON wire, so the
 * tape probe compares a tree against it where a binding has it. `parse_internal`
 * is the bench-only parse that converts nothing: no package publishes it, so it is called
 * as is — its success value `undefined` (or the FFI's empty payload), its failure returned
 * as the others' is. Absent where the binding was built without it — the N-API addon the
 * bench times is the shipped one, which compiles none (`tsv_napi`'s `bench` feature).
 */
export interface TsvEngine {
	parse_tape: Record<Language, EngineFn<Uint32Array | EngineFailure>>;
	parse_json?: Record<Language, EngineFn<string | EngineFailure>>;
	format: Record<Language, EngineFn<string | EngineFailure>>;
	parse_internal?: Record<Language, EngineFn<unknown>>;
}

/** A published function: the source, then the options bag. */
export type Published<T> = (source: string, options?: object) => T;

/** What a published function returns: its product under `key`, or the source's failure. */
type Outcome<K extends string, T> =
	({ ok: true } & { [key in K]: T }) | { ok: false; error: { message: string; frame: string } };

/**
 * The parse family `engine` publishes, wired as every package's `./parse` entry wires it:
 * `parse_<lang>` over the tape route (`create_tape_parse` over the raw tape exports). One
 * function for the timed table (`bind`) and the tape probe's untimed twin (`lib/tape_probe.ts`),
 * so the probe asks the wiring the rows run.
 */
export const publish_parse = (engine: TapeProbeEngine): Record<string, Published<unknown>> =>
	create_parse_api({ parse: create_tape_parse(engine.parse_tape) });

/** What `bind` leaves: the engine as given, and the facade's functions over it. */
interface Bound {
	engine: TsvEngine;
	parse: Record<Language, Published<Outcome<'ast', unknown>>>;
	format: Record<Language, Published<Outcome<'code', string>>>;
}

/**
 * A failed result as the row's rejection: the harness reads a rejection from a THROW, as it
 * does from every third-party row (`lib/reject_probe.ts`), so a row unwraps the result as a
 * consumer does and throws the failure's message — as a `TsvRejection`, so the crash
 * classifier (`is_tsv_crash`) reads it as the verdict it is whatever its text says, apart
 * from what the engine itself threw. Only the failure path pays it.
 */
const rejected = (error: { message: string; frame: string }): TsvRejection =>
	new TsvRejection(`${error.message}\n${error.frame}`);

// The bags a call passes, built once: a consumer writes its bag as a literal, but one
// allocated per timed call here would be the harness's allocation charged to the row
// (the reason the wrappers resolve their export tables once).
const SOURCE_TYPE_OPTIONS = {
	script: { sourceType: 'script' },
	module: { sourceType: 'module' }
} as const;
const LOCATIONS_OPTIONS = { locations: true } as const;
const LOCATIONS_SOURCE_TYPE_OPTIONS = {
	script: { locations: true, sourceType: 'script' },
	module: { locations: true, sourceType: 'module' }
} as const;

/** The bag that names `dialect`, beside the goal when there is one. No timed call passes it. */
const dialect_options = (dialect: Dialect, source_type?: ParseGoal): object =>
	source_type === undefined ? { dialect } : { sourceType: source_type, dialect };

const per_language = <T>(of: (language: Language) => T): Record<Language, T> => ({
	svelte: of('svelte'),
	typescript: of('typescript'),
	css: of('css')
});

/**
 * The call a scoped init probes: the row's own when it names one, else its
 * operation's default — the default parse, or the format.
 */
const scope_call = (scope: InitScope): BindingCall =>
	scope.call ?? (scope.operation === 'parse' ? 'parse' : 'format');

/**
 * Shared base of tsv's three binding wrappers: the published calls, once.
 *
 * A wrapper owns how its binding loads and marshals; what its rows call is the same
 * whichever engine it loaded — the published API for `parse` / `parse_with_locations` /
 * `format`, the raw export for the bench-only `parse_internal` — so those live here.
 * The wrapper hands its flat exports to `bind` from `init()`, ahead of its init probes
 * — which then probe the row's own call, facade included.
 *
 * Each method is one table lookup away from the facade's function, so a row carries no
 * more of the harness than a wrapper calling its export directly would.
 */
export abstract class TsvBinding extends BaseImplementation {
	readonly parse_languages = LANGUAGES;
	readonly format_languages = LANGUAGES;

	#bound: Bound | null = null;

	/** Publish `engine` — the wrapper's `init()` calls this once its binding has loaded. */
	protected bind(engine: TsvEngine): void {
		const published: Record<string, Published<unknown>> = {
			...publish_parse(engine),
			...create_format_api(engine.format)
		};
		this.#bound = {
			engine,
			parse: per_language(
				(language) => published[`parse_${language}`] as Published<Outcome<'ast', unknown>>
			),
			format: per_language(
				(language) => published[`format_${language}`] as Published<Outcome<'code', string>>
			)
		};
	}

	/**
	 * The wrapper's init self-checks, run once `bind` has published the engine: every
	 * row's call still THROWS on a source tsv rejects (`lib/reject_probe.ts`), the
	 * parse wire is the span-only one (`lib/locations_probe.ts`), and the parse runs
	 * through the tape (`lib/tape_probe.ts`), decoding to the JSON wire's tree where the
	 * binding emits one. An unscoped init also checks that the dialect reaches the engine.
	 * Through the wrapper's own methods, so each probes the call the rows make, facade
	 * included.
	 *
	 * Unscoped (pre-flight, the gates), the whole call × language matrix. With a
	 * `scope` — a timed row's own process — only that row's call and language: this
	 * binding is one slot behind every tsv row, and probing the rest would send the
	 * other engine functions, or the row's own under another option, through the
	 * facade's shared call sites ahead of the clock — the cross-row confound the row's
	 * process exists to remove. So the span-only and tape probes, which ask the default
	 * parse, run there only for the default parse's own row, and the tape probe's routing
	 * half — an untimed twin of the published table, which would share the timed
	 * closures' type feedback — runs only unscoped; pre-flight has asked both of this
	 * artifact for every row, and each row's process checks it loads that artifact.
	 *
	 * @param binding - the row-facing name, so a throw names which binding failed
	 * @param artifact - what the binding loaded and how to rebuild it
	 * @param scope - the timed row the process is for, if any — see `InitScope`
	 * @throws if a probe fails — tsv's bindings are required, so this stops the run
	 */
	protected probe(
		binding: string,
		artifact: LocationsProbeArtifact,
		scope: InitScope | undefined
	): void {
		assert_binding_reports_rejection(binding, this, scope);
		// the timed rows name no dialect, so a scoped process skips this
		if (scope === undefined) this.#probe_dialect(binding);
		if (scope === undefined || scope_call(scope) === 'parse') {
			const languages = scope === undefined ? LANGUAGES : [scope.language];
			assert_binding_emits_span_only(binding, artifact, this, languages);
			assert_binding_parses_through_tape(
				binding,
				artifact,
				this,
				languages,
				scope === undefined ? publish_parse : null
			);
		}
	}

	/** The dialect reaches the engine: JS alone reads this text. */
	#probe_dialect(binding: string): void {
		const source = 'f(a < b, c >\n d);';
		this.parse(source, 'typescript', undefined, 'js');
		let refused = false;
		try {
			this.parse(source, 'typescript');
		} catch {
			refused = true;
		}
		if (!refused) throw new Error(`${binding}: parse() reads JS with no dialect named`);
	}

	/** Drop the engine. A wrapper holding more (a library handle) overrides and calls up. */
	dispose(): void {
		this.#bound = null;
	}

	private get bound(): Bound {
		if (!this.#bound) throw new Error('tsv binding not initialized');
		return this.#bound;
	}

	/** Whether the loaded build compiles the bench-only `parse_internal_*`. */
	get has_parse_internal(): boolean {
		return this.bound.engine.parse_internal !== undefined;
	}

	/** The flat exports beneath the published API, as `bind` was given them. */
	get engine(): TsvEngine {
		return this.bound.engine;
	}

	/**
	 * `parse_<lang>(source)` — the package's default parse, the span-only tree, unwrapped
	 * from its result (a failure thrown, see `rejected`).
	 *
	 * A call with no goal passes no bag at all, which is every call on the perf surface.
	 * `goal_for` withholds the goal for Svelte and CSS, which refuse a set source type;
	 * the conformance surface's goal-tagged TypeScript files pass theirs as `sourceType`, and its
	 * JS files `dialect: 'js'`, as the corpus comparisons do.
	 */
	parse(source: string, language: Language, goal?: ParseGoal, dialect?: Dialect): unknown {
		const parse = this.bound.parse[language];
		const source_type = goal_for(language, goal);
		const read_as = dialect_for(language, dialect);
		const result =
			read_as !== undefined
				? parse(source, dialect_options(read_as, source_type))
				: source_type === undefined
					? parse(source)
					: parse(source, SOURCE_TYPE_OPTIONS[source_type]);
		if (result.ok) return result.ast;
		throw rejected(result.error);
	}

	/** `parse_<lang>(source, {locations: true})` — the default parse plus `loc`. */
	parse_with_locations(source: string, language: Language, goal?: ParseGoal): unknown {
		const source_type = goal_for(language, goal);
		const result = this.bound.parse[language](
			source,
			source_type === undefined ? LOCATIONS_OPTIONS : LOCATIONS_SOURCE_TYPE_OPTIONS[source_type]
		);
		if (result.ok) return result.ast;
		throw rejected(result.error);
	}

	/**
	 * `format_<lang>(source)` — no source type named: the shipped default on every
	 * surface, and the one that reaches the module-then-script fallback
	 * (`tsv_ts::__private::parse_or_fallback`). Unwrapped as `parse` is. A `dialect` is
	 * passed by the corpus comparison alone.
	 */
	format(source: string, language: Language, dialect?: Dialect): string {
		const format = this.bound.format[language];
		const read_as = dialect_for(language, dialect);
		const result =
			read_as === undefined ? format(source) : format(source, dialect_options(read_as));
		if (result.ok) return result.code;
		throw rejected(result.error);
	}

	/**
	 * The bench-only parse that converts nothing — the raw export, past the facade, so
	 * the goal is handed over as the engine takes it (withheld for Svelte and CSS, as
	 * above: every binding refuses a set one there rather than ignoring it).
	 */
	parse_internal(source: string, language: Language, goal?: ParseGoal, dialect?: Dialect): void {
		const internal = this.bound.engine.parse_internal;
		if (internal === undefined) {
			throw new Error(
				`${this.constructor.name}: this build compiles no parse_internal_* (its \`bench\` feature)`
			);
		}
		const outcome = internal[language](
			source,
			goal_for(language, goal),
			dialect_for(language, dialect)
		);
		// a returned failure is the row's rejection, thrown as `rejected` throws a result's
		if (typeof outcome === 'object' && outcome !== null) {
			throw rejected(read_failure(outcome, PARSE_KINDS).error as EngineFailure['error']);
		}
	}
}
