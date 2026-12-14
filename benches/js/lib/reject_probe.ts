/**
 * The shared "does this binding still REPORT a rejection" probe, for tsv's three
 * front-ends.
 *
 * A row's coverage number is only as good as its error surface. The failure mode is
 * not that a tool crashes — that is loud — but that it stops SAYING it refused, at
 * which point every file it rejected counts as processed and the row publishes a
 * fabricated 100%. The oxc WASI binding did exactly this through a consume-once
 * `errors` getter (benches/js/CLAUDE.md §Known Issues), which is why
 * `lib/oxc.ts`'s `assert_oxc_rejects_invalid` exists.
 *
 * tsv's own bindings share that shape, and one of them has no other guard:
 *
 * - **FFI** returns a payload either way, so `NativeImplementation.call_ffi` decides
 *   "rejected" from the `out_status` word `tsv_ffi` writes beside `out_len`. Break
 *   that — a caller reading the wrong slot, an export that stops writing — and
 *   `format` silently returns the error JSON *as the formatted output*, scoring every
 *   refusal as a success. The second of those is closed structurally rather than by
 *   this probe: `call_ffi` seeds a `STATUS_UNWRITTEN` sentinel before every call, so
 *   an unwritten status throws instead of inheriting the last call's verdict. This
 *   probe is what covers the first, and it covers it BEHAVIORALLY — the only way to
 *   ask whether a refusal still arrives as one.
 * - **N-API** and **WASM** return a failure as `{ok: false, error}`, and `lib/tsv_api.ts`
 *   turns it into the throw a row reads (`rejected`). Probed anyway, and for the reason
 *   the yuku wrapper gives for probing an option whose loss would be loud: a shared
 *   question asked at one site and not the others is free to drift, and the cost
 *   here is one call per row at init.
 *
 * The status word REPLACED a content sniff — a `startsWith('{"error"')` test on the
 * decoded payload, sound only because tsv normalizes strings to single quotes, i.e. a
 * correctness dependency on a *style* setting over a channel carrying arbitrary
 * formatted source. This probe is what made that fragility legible, and it guards the
 * replacement on exactly the same terms.
 *
 * The existing detector for the FFI case is the accept-set half of
 * `check_variant_parity` (native accepts, wasm rejects → a divergence). It is
 * warning-only, and on the perf corpus — where tsv parses and formats every file —
 * no file exercises it at all, so it can be green while the surface is broken.
 *
 * ONE probe and one grader for all three bindings rather than a copy per wrapper,
 * on the rule `lib/format_config_probe.ts` follows: a second spelling of the same
 * question is free to drift into asking a different one. Which is also why the
 * grader takes the IMPL and walks every operation itself — a per-binding call list
 * would let a binding quietly probe fewer rows than it publishes.
 *
 * The third-party wrappers that decide success by a thrown exception alone ask the
 * same question through `assert_tool_rejects_invalid`, below — one grader for them
 * too, the wrappers that turn a DIAGNOSTIC channel into the throw included (biome,
 * tsc, yuku, oxc). `lib/oxc.ts` keeps one more probe beside its reader, of the raw
 * module: two bindings share that reader, and it names a moved severity vocabulary
 * where this one can only say the row accepted.
 *
 * @module
 */

import { env } from 'node:process';
import { crash_text, is_tsv_crash } from './divergence/panic_errors.ts';
import {
	type BindingCall,
	type InitScope,
	type Language,
	LANGUAGES,
	type ParseGoal
} from './types.ts';

/**
 * Make prettier-plugin-svelte REPORT an embedded block it could not format, instead
 * of echoing it verbatim.
 *
 * When the embedded formatter throws on a `<script>` or `<style>`, the plugin's
 * default is to print that block back unchanged and return normally — the no-op
 * class this module exists for, inside the BASELINE: `<script>let x = ;</script>`
 * formats "successfully". `PRETTIER_DEBUG` flips that catch into a rethrow, and
 * oxfmt's bundled copy of the plugin reads the same variable (its svelte path then
 * reports the failure through `errors`). Read at CALL time on all three runtimes
 * (verified), so setting it from `init()` is early enough.
 *
 * It costs the success path nothing — the variable is read only inside the catch —
 * so the timed rows are unmoved, and no perf-corpus file takes that catch today
 * (measured over every `.svelte` file in the snapshot, both tools). The corpus
 * tools already run under it via their tasks; `??=` leaves their spelling alone.
 * The prettier cache keys on the variable, so a run that reaches this first simply
 * shares the tasks' keyspace.
 */
export function surface_embedded_format_errors(): void {
	env.PRETTIER_DEBUG ??= '1';
}

/**
 * A source every tsv entry point must refuse: a Svelte component whose `<script>`
 * holds an expression-position `;`.
 *
 * Svelte rather than bare TypeScript because it drives the embedding path too, and
 * shallow enough that no grammar change makes it legal. The refusal this probes is
 * language-independent — `tsv_ffi` writes its status through one function
 * (`bytes_to_ptr`) for every export, and the other two bindings throw — so one
 * language proves the mechanism for all of them.
 */
const REJECT_PROBE_SOURCE = '<script>let x = ;</script>';

/**
 * A source per language that every tool in scope must refuse — shallow enough that
 * no grammar change makes one legal, and each verified to be REJECTED today by every
 * wrapper that probes with it (an error-recovering tool needs a source its recovery
 * still reports: malva and postcss both accept `a { color: ; }`, and both refuse the
 * unclosed block).
 */
export const INVALID_SOURCES: Readonly<Record<Language, string>> = {
	svelte: REJECT_PROBE_SOURCE,
	typescript: 'const x = ;',
	css: 'a{color:red'
};

/**
 * The goal arguments a parse probe should cover for `language`: unset (what the perf
 * surface passes) and, for TypeScript, both explicit goals (what the conformance
 * surface passes for a goal-tagged file). An explicit goal takes a DIFFERENT BRANCH in
 * most wrappers — a second options bag, a second source-type code, a re-parse that
 * bypasses the default parser — so a probe that leaves it unset proves nothing about
 * the path the published coverage is measured through. The goal is inert for the other
 * languages, so they get the one call.
 */
export function probe_goals(language: Language): ReadonlyArray<ParseGoal | undefined> {
	return language === 'typescript' ? [undefined, 'module', 'script'] : [undefined];
}

const accepted_invalid_error = (
	tool: string,
	operation: string,
	language: Language,
	hint?: string
): Error =>
	new Error(
		`${tool}: ${operation}() ACCEPTED an invalid ${language} source — the wrapper decides ` +
			`success by the absence of a throw, so a tool that starts error-recovering or handing ` +
			`its input back would count every rejected file as processed: free files in its timed ` +
			`sweep and a fabricated coverage. ${hint ? `${hint} ` : ''}See lib/reject_probe.ts.`
	);

/**
 * Assert a THIRD-PARTY wrapper's `operation` still throws on `INVALID_SOURCES[language]`,
 * failing the impl loudly when it doesn't.
 *
 * The same question `assert_binding_reports_rejection` asks of tsv's bindings, for the
 * wrappers whose only success test is "it did not throw". That test is sound exactly
 * as long as the tool's failure mode stays a throw, and nothing else in the harness
 * can see it stop being one: on a corpus that is mostly already formatted, output
 * equal to input is the EXPECTED result, so a no-op is structurally invisible, and
 * `empty_output_error` catches only a zero-length result. biome's `formatContent` sat
 * in this class — it returns the input beside a diagnostic instead of throwing — and
 * published a full coverage until `lib/biome.ts` began reading the diagnostics.
 *
 * Called from the wrapper's `init()`, once per published operation × language, through
 * the wrapper's OWN method so the probe runs the call the timed row makes. An optional
 * impl that fails it lands in `unavailable`, which withdraws the rows it would have
 * contaminated.
 *
 * @param tool - the row-facing name, so the throw names which one failed
 * @param operation - the wrapper method probed, for the message
 * @param language - which `INVALID_SOURCES` entry to hand it
 * @param run - the wrapper call, given the invalid source
 * @param hint - where to look, for a wrapper whose throw is its OWN reading of a diagnostic channel
 */
export function assert_tool_rejects_invalid(
	tool: string,
	operation: string,
	language: Language,
	run: (source: string) => unknown,
	hint?: string
): void {
	try {
		run(INVALID_SOURCES[language]);
	} catch {
		// The expected outcome: the tool surfaced the refusal.
		return;
	}
	throw accepted_invalid_error(tool, operation, language, hint);
}

/**
 * `assert_tool_rejects_invalid` for a PARSE row: every language the wrapper parses, at
 * every goal the harness can hand it (`probe_goals`). One spelling of that walk, so a
 * wrapper cannot probe fewer goals than its row is called with.
 *
 * @param tool - the row-facing name
 * @param languages - the wrapper's `parse_languages`
 * @param parse - the row's own call; a wrapper with no goal axis ignores the third argument
 * @param operation - the method's name, for a wrapper that publishes a second parse row
 */
export function assert_parser_rejects_invalid(
	tool: string,
	languages: readonly Language[],
	parse: (source: string, language: Language, goal?: ParseGoal) => unknown,
	operation = 'parse'
): void {
	for (const language of languages) {
		for (const goal of probe_goals(language)) {
			assert_tool_rejects_invalid(tool, `${operation}[${goal ?? 'unset'}]`, language, (source) =>
				parse(source, language, goal)
			);
		}
	}
}

/**
 * Assert a TypeScript parse row's goal axis SWINGS, in both directions, at every goal
 * `probe_goals` hands it — and that an UNSET goal reads as `module`, the goal tsv,
 * acorn, yuku and swc parse an untagged file at (`SourceFile.goal`).
 *
 * For a tool that infers the goal itself when none is passed, or ignores an unknown
 * `sourceType` value silently, an inert goal is invisible to every other probe: oxc
 * guesses from the file name and reads an import-free `file.ts` as a SCRIPT, so with
 * the goal left unset `var await = 1;` parsed, crediting the row with script-only
 * syntax on every untagged file of the conformance surface. `var await` is legal at
 * Script alone, so it pins the axis. (`import` is no probe: oxc accepts an import
 * declaration at Script, a parser difference rather than a dropped option.)
 *
 * @param tool - the row-facing name
 * @param parse - the row's own call, throwing on a rejection
 */
export function assert_parse_goal_swings(
	tool: string,
	parse: (source: string, goal?: ParseGoal) => unknown
): void {
	const accepts = (source: string, goal?: ParseGoal): boolean => {
		try {
			parse(source, goal);
			return true;
		} catch {
			return false;
		}
	};
	for (const goal of probe_goals('typescript')) {
		const script = goal === 'script';
		if (accepts('var await = 1;', goal) !== script) {
			throw new Error(
				`${tool}: the parse goal did not land at ${goal ?? 'unset'} — \`var await\` must parse at ` +
					'Script alone, and an unset goal must read as Module. ' +
					'See `assert_parse_goal_swings` in lib/reject_probe.ts.'
			);
		}
	}
}

/** `assert_tool_rejects_invalid` for a wrapper whose call is async-only. */
export async function assert_tool_rejects_invalid_async(
	tool: string,
	operation: string,
	language: Language,
	run: (source: string) => Promise<unknown>
): Promise<void> {
	try {
		await run(INVALID_SOURCES[language]);
	} catch {
		return;
	}
	throw accepted_invalid_error(tool, operation, language);
}

/** The operations a tsv binding exposes, each of which is a published row. */
export interface RejectProbeTarget {
	parse(source: string, language: Language, goal?: ParseGoal): unknown;
	parse_with_locations(source: string, language: Language, goal?: ParseGoal): unknown;
	parse_internal(source: string, language: Language, goal?: ParseGoal): void;
	format(source: string, language: Language): string;
	/** `false` for a build that compiles no `parse_internal_*` (the shipped N-API addon),
	 * whose `parse_internal` is then no row's and is not probed. */
	readonly has_parse_internal?: boolean;
}

/**
 * Assert every operation `binding` publishes still THROWS on an invalid source, in
 * every language and at every goal it publishes a row for, failing the impl loudly
 * when one of them doesn't, or when what it throws is a crash (`is_tsv_crash`) rather than
 * the refusal.
 *
 * Called from the wrapper's `init()`. tsv's bindings are `init_required`, so this
 * stops the run rather than dropping a row — correct, and the same rule the
 * optional impls follow: a failed self-check withdraws what it contaminates, and
 * for the subject of the benchmark that is every number the run would publish.
 *
 * Every operation rather than one, because a binding can lose its refusal on one
 * export and keep it on the others: each is a separate generated entry point, and
 * `parse_internal` is the one whose payload carries no tell at all — it is empty on
 * success, so nothing but the status distinguishes it from a refusal. Every language
 * and goal for the same reason one level down: each `<operation>_<language>` is its own
 * generated export, and the goal selects the source-type code the call hands it — the
 * unset one being `format`'s module-then-script fallback, which no other code reaches.
 *
 * A timed row's process passes its `scope`, and is then probed on that row's
 * language and call alone: every other export, or the same export under another
 * option, is one more shape through the facade's shared call sites before the clock
 * starts, which is the cross-row type feedback the row's own process exists to keep
 * out. The unscoped pre-flight has already graded the whole matrix on the same
 * artifact this run.
 *
 * @param binding - the row-facing name, so the throw names which one failed
 * @param impl - the binding, called through its own methods so each keeps its receiver
 * @param scope - the timed row the process is for — see `InitScope`
 */
export function assert_binding_reports_rejection(
	binding: string,
	impl: RejectProbeTarget,
	scope?: InitScope
): void {
	const probed = (call: BindingCall, operation: 'parse' | 'format'): boolean =>
		scope === undefined ||
		(scope.call === undefined ? scope.operation === operation : scope.call === call);
	const operations: Array<[string, () => unknown]> = [];
	for (const language of scope === undefined ? LANGUAGES : [scope.language]) {
		const source = INVALID_SOURCES[language];
		for (const goal of probe_goals(language)) {
			const at = `${language}${goal ? `, ${goal}` : ''}`;
			if (probed('parse', 'parse')) {
				operations.push([`parse[${at}]`, () => impl.parse(source, language, goal)]);
			}
			if (probed('parse_with_locations', 'parse')) {
				operations.push([
					`parse_with_locations[${at}]`,
					() => impl.parse_with_locations(source, language, goal)
				]);
			}
			if (impl.has_parse_internal !== false && probed('parse_internal', 'parse')) {
				operations.push([
					`parse_internal[${at}]`,
					() => impl.parse_internal(source, language, goal)
				]);
			}
		}
		if (probed('format', 'format')) {
			operations.push([`format[${language}]`, () => impl.format(source, language)]);
		}
	}
	for (const [operation, run] of operations) {
		let accepted = false;
		try {
			run();
			accepted = true;
		} catch (e) {
			// a crash is no refusal: the binding's error surface holds, but tsv broke on the source
			if (is_tsv_crash(e)) {
				throw new Error(
					`${binding}: ${operation}() CRASHED on a source tsv rejects (${crash_text(e)}) — a ` +
						`panic or a trap, never the refusal this probe expects. See lib/reject_probe.ts.`
				);
			}
			// The expected outcome: the binding surfaced the refusal.
		}
		if (accepted) {
			throw new Error(
				`${binding}: ${operation}() ACCEPTED a source tsv rejects — the binding's error ` +
					`surface no longer reports a refusal, so every rejected file would count as ` +
					`processed and this row's coverage would be fabricated. See lib/reject_probe.ts.`
			);
		}
	}
}

/**
 * Assert that a row's JS mode lands: a type annotation parses as TypeScript and is refused
 * as JavaScript. A mode that stops landing is silent otherwise, since most JS parses either
 * way, and would score the conformance surface's JS files under TypeScript's rules again.
 */
export function assert_js_mode_swings(
	row: string,
	parse: (source: string, js: boolean) => unknown
): void {
	for (const js of [false, true]) {
		let accepted = true;
		try {
			parse('let a: b;', js);
		} catch {
			accepted = false;
		}
		if (accepted === js) {
			throw new Error(
				`${row}: a type annotation was ${accepted ? 'accepted' : 'refused'} in ` +
					`${js ? 'JS' : 'TypeScript'} mode — the language option did not land`
			);
		}
	}
}

/** A static-semantic error no grammar production catches: a lexical name declared twice. */
const EARLY_ERROR_SOURCE = 'let a;\nlet a;\n';

/**
 * Assert that a tool's optional semantic pass is the only difference between its default row
 * and its `+semantic` one: the default call accepts an early error, the other refuses it.
 *
 * Both halves are silent failures otherwise. An option key upstream renames is ignored, which
 * would publish the default's verdicts under the `+semantic` label; a default that flips on
 * would do the reverse to the default row.
 *
 * @param row - the default row's name, so the throw names which tool moved
 * @param parse - the default row's call
 * @param parse_semantic - the `+semantic` row's call
 */
export function assert_semantic_pass_swings(
	row: string,
	parse: (source: string) => unknown,
	parse_semantic: (source: string) => unknown
): void {
	const refuses = (call: (source: string) => unknown): boolean => {
		try {
			call(EARLY_ERROR_SOURCE);
			return false;
		} catch {
			return true;
		}
	};
	if (refuses(parse)) {
		throw new Error(`${row}: the default parse refused an early error — its semantic pass is on`);
	}
	if (!refuses(parse_semantic)) {
		throw new Error(
			`${row}+semantic: an early error parsed cleanly — the semantic option did not land ` +
				`(upstream rename?)`
		);
	}
}
