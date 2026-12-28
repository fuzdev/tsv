/**
 * The parse-swap check — `npm run compile:via-tsv`: does tsv's Svelte AST drive Svelte's REAL
 * compiler to the same output as Svelte's own parser does?
 *
 * Every component is compiled twice by the sidecar's pinned Svelte
 * (`crates/tsv_debug/sidecar/node_modules/svelte`, the compile harness's oracle), client and
 * server, with the compile harness's options (`COMPILE_OPTIONS`) but for the mode: once stock,
 * once with tsv's parse swapped in through `lib/svelte_swap.ts` — a module hook that replaces only
 * the parse phase, so both sides share every other module of one Svelte instance and differ by the
 * AST alone. tsv's side is this checkout's build: the `corpus`-profile N-API addon behind the npm
 * facade's `parse_svelte` (a panic is caught and reported, never an abort).
 *
 * That is the check tsv's AST divergences from Svelte's (`docs/conformance_svelte.md`) rest on:
 * every divergence the compiler can see — key order, `Nth.selector`, the one import/export
 * shape, comments attached once, `loc` on nodes Svelte synthesizes — is claimed
 * compile-neutral, and a divergence that moves the output is a bug in tsv or in that claim.
 *
 * **Modes** (`MODES`): each component in the mode Svelte infers for it, as a consumer's build
 * compiles it, and one inferred legacy in runes mode as well. Inference alone would leave a
 * component that names no rune out of runes mode, where most of them compile too and to other
 * client code; runes mode alone refuses every legacy component.
 *
 * **Verdicts** per file, mode and target (`lib/compile_via_tsv_grade.ts`): `identical` (JS and CSS
 * byte for byte); `cosmetic` (the JS differs only in what the compile harness's canonical
 * reprint erases, or in comment position — `tsv_debug compile_parity --stdin`); `differs`,
 * `mode_differs` (whatever they print), `css_differs`; `swapped_fails` / `stock_fails` (one side
 * compiles, the other refuses); `both_fail` (one code, or tsv's parse failure against Svelte's) and `both_fail_differently`
 * (the swapped side past tsv's parse with another code); `panic`. A finding (`FINDINGS`) fails
 * the run. `both_fail` never does: the swap reports every tsv parse failure as
 * `js_parse_error`, Svelte's specific codes being the adapter's known non-goal. It compares no
 * output, though, so the report counts the components with no other verdict as not graded
 * (`is_graded`) and names the first of them, and a run that grades none fails.
 *
 * **Corpus**: `tests/fixtures_compile` plus every `.svelte` file of the `../corpora` snapshot's
 * placed collections (`COLLECTIONS` in `lib/corpus_collections.ts`); positional paths (files or directories)
 * replace it, for a narrowed run. The default run refuses a snapshot with uncommitted changes
 * (`lib/corpora_snapshot.ts`).
 *
 * Runs under Node (`benches/js/roots/compile_via_tsv.ts`); writes nothing. Not in `check` (it
 * needs the sidecar's install and the snapshot) — docs/compile_tooling.md §Parse-Swap Check.
 *
 * @module
 */

import { existsSync, readFileSync, statSync } from 'node:fs';
import { relative, resolve } from 'node:path';

import { check_artifact_freshness, native_artifact_check } from './lib/check_artifact_freshness.ts';
import {
	type CompileOutcome,
	classify_pair,
	FINDINGS,
	is_graded,
	type ParityReply,
	resolve_js_differs,
	type Verdict,
	VERDICTS,
	warnings_differ
} from './lib/compile_via_tsv_grade.ts';
import { CORPORA_COLLECTIONS, is_collection_path } from './lib/corpora.ts';
import { check_corpora_snapshot } from './lib/corpora_snapshot.ts';
import { CorpusLoader, DirectoryLoader, log_unplaced_collections } from './lib/corpus.ts';
import { is_tsv_crash } from './lib/divergence/panic_errors.ts';
import { first_line } from './lib/error_text.ts';
import type { StampGit } from './lib/harvest_stamp.ts';
import { NapiImplementation } from './lib/napi.ts';
import {
	import_svelte_compiler,
	install_svelte_swap,
	type SvelteSwapParse,
	svelte_swap
} from './lib/svelte_swap.ts';
import { publish_parse } from './lib/tsv_api.ts';
import { napi_library_path } from './lib/tsv_artifacts.ts';
import { type TsvDebugProgram, TsvDebugServer } from './lib/tsv_debug_server.ts';

/** What `run_compile_via_tsv` reaches beyond its reads. */
export interface CompileViaTsvDeps {
	/** Makes the checkout's `target/corpus/tsv_debug`, called once its freshness guard passed. */
	open_tsv_debug: () => TsvDebugProgram;
	/** `git` in the checkout, asked by the default run whether the snapshot is as committed. */
	git: StampGit;
}

/** The sidecar's Svelte, the compile harness's oracle — relative to the checkout's root. */
export const SIDECAR_SVELTE_DIR = 'crates/tsv_debug/sidecar/node_modules/svelte';

/** The compile fixtures, the default corpus's first root. */
export const COMPILE_FIXTURES_DIR = 'tests/fixtures_compile';

/** The cargo profile of the addon tsv's side loads (`build:napi:corpus`). */
const NAPI_PROFILE = 'corpus';

/** The targets every component is compiled for. */
export const TARGETS = ['client', 'server'] as const;
export type Target = (typeof TARGETS)[number];

/**
 * The compile harness's options (`docs/compile_tooling.md`, the sidecar's `svelte-compile`):
 * external CSS, a fixed `cssHash` and filename, so a compile is deterministic. The mode is
 * `MODES`'s.
 */
export const COMPILE_OPTIONS = {
	filename: 'input.svelte',
	dev: false,
	css: 'external',
	cssHash: (): string => 'svelte-tsvhash'
} as const;

/**
 * The modes a component is compiled in, each the `runes` option it passes. `inferred` leaves the
 * choice to Svelte's analysis (runes mode for a component that names a rune). `runes` is for the
 * components it infers legacy; for the rest it would repeat the inferred compile, since the
 * analysis reads the option only as an override and as `false`.
 */
export const MODES = { inferred: undefined, runes: true } as const;
export type Mode = keyof typeof MODES;
const MODE_NAMES = Object.keys(MODES) as Mode[];

/** One file's non-`identical` grade for one mode and target. */
export interface FileGrade {
	path: string;
	mode: Mode;
	target: Target;
	verdict: Verdict;
	/** The two sides' errors, where a side failed. */
	stock_error?: string;
	swapped_error?: string;
	/** The canonical diff's first differing line, for a `differs`. */
	detail?: string;
}

/** The parsed command line. */
export interface CompileViaTsvArgs {
	paths: string[];
	/** List every `both_fail` pair too, not only the findings and the `cosmetic` ones. */
	verbose: boolean;
}

/** Read the command line; throws on an unknown flag. */
export const parse_compile_via_tsv_args = (argv: readonly string[]): CompileViaTsvArgs => {
	const args: CompileViaTsvArgs = { paths: [], verbose: false };
	for (const arg of argv) {
		if (arg === '-v' || arg === '--verbose') args.verbose = true;
		else if (arg.startsWith('-')) throw new Error(`unknown flag ${arg} (accepted: -v, --verbose)`);
		else args.paths.push(arg);
	}
	return args;
};

/**
 * The check over the default corpus or `args.paths`, printing its report.
 * @returns the exit code: `2` for a path that does not exist, `1` on any finding or harness
 * failure, else `0`
 */
export async function run_compile_via_tsv(
	deps: CompileViaTsvDeps,
	args: CompileViaTsvArgs
): Promise<number> {
	const default_corpus = args.paths.length === 0;
	if (default_corpus && !(await check_corpora_snapshot(deps.git))) return 1;
	if (!existsSync(SIDECAR_SVELTE_DIR)) {
		console.error(
			`✗ ${SIDECAR_SVELTE_DIR} is missing — install the sidecar: npm ci --prefix crates/tsv_debug/sidecar`
		);
		return 1;
	}
	const missing = args.paths.filter((path) => !existsSync(path));
	if (missing.length > 0) {
		console.error(`✗ no such path: ${missing.join(', ')}`);
		return 2;
	}
	await check_artifact_freshness([native_artifact_check(NAPI_PROFILE)]);

	let svelte_dir: string;
	try {
		svelte_dir = install_svelte_swap(SIDECAR_SVELTE_DIR);
	} catch (e) {
		console.error(`✗ ${first_line(e)}`);
		return 1;
	}
	const { compile } = await import_svelte_compiler(svelte_dir);
	const napi = new NapiImplementation(napi_library_path(NAPI_PROFILE));
	await napi.init();
	const facade_parse = publish_parse(napi.engine).parse_svelte as SvelteSwapParse;
	// Counted, so the run proves its swapped side parsed with tsv: one call per swapped compile.
	// A hook that failed to take (the compiler loaded before it) would compile stock twice and
	// grade every file `identical`.
	let tsv_parses = 0;
	const parse_svelte: SvelteSwapParse = (source, options) => {
		tsv_parses++;
		return facade_parse(source, options);
	};
	const parity = await TsvDebugServer.start<{ left: string; right: string }, ParityReply>(
		'compile_parity',
		deps.open_tsv_debug
	);

	const started = performance.now();
	const files = await load_files(args.paths);
	const svelte_version = (
		JSON.parse(readFileSync(`${svelte_dir}/package.json`, 'utf8')) as { version: string }
	).version;
	console.log(
		`compile:via-tsv: svelte ${svelte_version} stock vs the same with tsv's parse swapped in ` +
			`(the ${NAPI_PROFILE} addon); ${files.length} file(s), client and server`
	);
	if (default_corpus) await log_unplaced_collections();

	const compile_side = (
		source: string,
		mode: Mode,
		target: Target,
		swapped: boolean
	): CompileOutcome => {
		svelte_swap.parse_svelte = swapped ? parse_svelte : null;
		try {
			const result = compile(source, {
				...COMPILE_OPTIONS,
				runes: MODES[mode],
				generate: target
			});
			return {
				ok: true,
				runes: result.metadata.runes,
				js: result.js.code,
				css: result.css?.code ?? null,
				warnings: result.warnings.map((w) =>
					w.start === undefined ? w.code : `${w.code}@${w.start.character}`
				)
			};
		} catch (e) {
			const code = (e as { code?: unknown }).code;
			return {
				ok: false,
				code: typeof code === 'string' ? code : null,
				message: first_line(e),
				crash: swapped && is_tsv_crash(e)
			};
		} finally {
			svelte_swap.parse_svelte = null;
		}
	};

	const columns: Column[] = MODE_NAMES.flatMap((mode) =>
		TARGETS.map((target) => ({ mode, target, counts: new Map(VERDICTS.map((v) => [v, 0])) }))
	);
	const graded: FileGrade[] = [];
	const ungraded: string[] = [];
	let swapped_compiles = 0;
	let warnings_differing = 0;
	let both_fail_parse_codes = 0;
	const failures: string[] = [];

	for (const file of files) {
		const verdicts: Verdict[] = [];
		let inferred_runes = false;
		for (const { mode, target, counts } of columns) {
			if (mode === 'runes' && inferred_runes) continue;
			const stock = compile_side(file.content, mode, target, false);
			if (mode === 'inferred' && stock.ok && stock.runes) inferred_runes = true;
			const swapped = compile_side(file.content, mode, target, true);
			swapped_compiles++;
			const pair = classify_pair(stock, swapped);
			let verdict: Verdict;
			let detail: string | undefined;
			if (pair === 'js_differs') {
				let reply: ParityReply;
				try {
					reply = await parity.ask({
						left: stock.ok ? stock.js : '',
						right: swapped.ok ? swapped.js : ''
					});
				} catch (e) {
					console.error(`✗ ${first_line(e)}, on ${file.path}`);
					parity.kill();
					return 1;
				}
				if ('panic' in reply)
					failures.push(`compile_parity panicked on ${file.path}: ${reply.panic}`);
				verdict = resolve_js_differs(reply);
				if ('error' in reply) detail = reply.error;
				else if ('left' in reply) detail = first_difference(reply.left, reply.right);
			} else {
				verdict = pair;
			}
			if (warnings_differ(stock, swapped)) warnings_differing++;
			if (verdict === 'both_fail' && !stock.ok && !swapped.ok && stock.code !== swapped.code) {
				both_fail_parse_codes++;
			}
			counts.set(verdict, counts.get(verdict)! + 1);
			verdicts.push(verdict);
			if (verdict !== 'identical') {
				graded.push({
					path: file.path,
					mode,
					target,
					verdict,
					...(stock.ok ? {} : { stock_error: `${stock.code ?? 'error'}: ${stock.message}` }),
					...(swapped.ok
						? {}
						: { swapped_error: `${swapped.code ?? 'error'}: ${swapped.message}` }),
					...(detail === undefined ? {} : { detail })
				});
			}
		}
		if (!is_graded(verdicts)) ungraded.push(file.path);
	}

	try {
		await parity.close();
	} catch (e) {
		failures.push(first_line(e));
	}
	if (files.length === 0) failures.push('the corpus is empty — nothing was compiled');
	else if (ungraded.length === files.length)
		failures.push('no component compiled on either side — nothing was graded');
	if (tsv_parses !== swapped_compiles) {
		failures.push(
			`tsv parsed ${tsv_parses} time(s) over ${swapped_compiles} swapped compile(s) — the swap ` +
				"did not take, so the swapped side is not tsv's"
		);
	}

	print_report(columns, graded, { warnings_differing, both_fail_parse_codes }, args.verbose);
	const findings = graded.filter((g) => FINDINGS.has(g.verdict));
	const seconds = ((performance.now() - started) / 1000).toFixed(1);
	console.log(
		`${files.length} component(s): ${files.length - ungraded.length} graded, ${ungraded.length} not graded ` +
			`(refused by both sides in every mode); ${swapped_compiles} compile pair(s) — ${seconds}s`
	);
	for (const path of ungraded.slice(0, MAX_UNGRADED_LISTED)) console.log(`  not graded: ${path}`);
	if (ungraded.length > MAX_UNGRADED_LISTED)
		console.log(`  … and ${ungraded.length - MAX_UNGRADED_LISTED} more (-v lists each refusal)`);
	if (findings.length > 0 || failures.length > 0) {
		console.error(
			`\n✗ ${findings.length} finding(s)${failures.length > 0 ? `, ${failures.length} harness failure(s)` : ''}`
		);
		for (const f of failures) console.error(`  ${f}`);
		return 1;
	}
	console.log("✓ tsv's parse drives Svelte's compiler to the same output as its own");
	return 0;
}

/** The corpus: `paths` when given, else the compile fixtures and the snapshot's `.svelte`. */
async function load_files(
	paths: readonly string[]
): Promise<Array<{ path: string; content: string }>> {
	const quiet = (): void => {};
	const files: Array<{ path: string; content: string }> = [];
	const add_dir = async (dir: string): Promise<void> => {
		for (const f of await new DirectoryLoader(dir).load(quiet)) {
			if (f.path.endsWith('.svelte'))
				files.push({ path: relative('.', f.path), content: f.content });
		}
	};
	if (paths.length > 0) {
		for (const path of paths) {
			if (statSync(path).isDirectory()) await add_dir(path);
			else files.push({ path, content: readFileSync(path, 'utf8') });
		}
		return files;
	}
	await add_dir(COMPILE_FIXTURES_DIR);
	const collections_root = resolve(CORPORA_COLLECTIONS);
	for (const f of await new CorpusLoader('gates', { only: is_collection_path }).load(quiet)) {
		if (f.path.endsWith('.svelte')) {
			files.push({
				path: `${CORPORA_COLLECTIONS}/${relative(collections_root, f.path)}`,
				content: f.content
			});
		}
	}
	return files;
}

/** One column of the verdict table: a mode and target, and how many files got each verdict. */
interface Column {
	mode: Mode;
	target: Target;
	counts: Map<Verdict, number>;
}

/** Components not graded listed by path before the rest are only counted. */
const MAX_UNGRADED_LISTED = 20;

/** The verdict table, a column per mode and target, then the non-identical files. */
function print_report(
	columns: readonly Column[],
	graded: readonly FileGrade[],
	notes: { warnings_differing: number; both_fail_parse_codes: number },
	verbose: boolean
): void {
	const width = Math.max(...VERDICTS.map((v) => v.length));
	const heads = columns.map((c) => `${c.mode} ${c.target}`);
	console.log(`\n${''.padEnd(width)}  ${heads.join('  ')}`);
	for (const verdict of VERDICTS) {
		const cells = columns.map((c, i) => String(c.counts.get(verdict)!).padStart(heads[i]!.length));
		const mark = FINDINGS.has(verdict) && cells.some((c) => c.trim() !== '0') ? '  ✗' : '';
		console.log(`${verdict.padEnd(width)}  ${cells.join('  ')}${mark}`);
	}
	if (notes.both_fail_parse_codes > 0) {
		console.log(
			`(${notes.both_fail_parse_codes} both_fail pair(s) are tsv's \`js_parse_error\` against ` +
				"another of Svelte's codes — the error-code non-goal; -v lists them)"
		);
	}
	if (notes.warnings_differing > 0) {
		console.log(
			`(warnings differ on ${notes.warnings_differing} compiled pair(s) — reported, not graded)`
		);
	}
	const listed = graded.filter(
		(g) => verbose || FINDINGS.has(g.verdict) || g.verdict === 'cosmetic'
	);
	if (listed.length === 0) return;
	console.log('');
	for (const g of listed) {
		const why = [
			g.stock_error && `stock ${g.stock_error}`,
			g.swapped_error && `swapped ${g.swapped_error}`,
			g.detail
		]
			.filter(Boolean)
			.join('; ');
		console.log(
			`${FINDINGS.has(g.verdict) ? '✗' : '·'} ${g.verdict} [${g.mode} ${g.target}] ${g.path}${why ? ` — ${why}` : ''}`
		);
	}
}

/** The first line where the swapped side's canonical JS departs from stock's. */
function first_difference(stock: string, swapped: string): string {
	const a = stock.split('\n');
	const b = swapped.split('\n');
	for (let i = 0; i < Math.max(a.length, b.length); i++) {
		if (a[i] !== b[i]) {
			return `canonical line ${i + 1}: stock ${JSON.stringify(a[i] ?? '')}, swapped ${JSON.stringify(b[i] ?? '')}`;
		}
	}
	return 'the canonical reprints differ';
}
