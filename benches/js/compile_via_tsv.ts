/**
 * The parse-swap check — `npm run compile:via-tsv`: does tsv's Svelte AST drive Svelte's REAL
 * compiler to the same output as Svelte's own parser does?
 *
 * Every component is compiled twice by the sidecar's pinned Svelte
 * (`crates/tsv_debug/sidecar/node_modules/svelte`, the compile harness's oracle), client and
 * server, with the compile harness's options (`COMPILE_OPTIONS`): once stock, once with tsv's
 * parse swapped in through `lib/svelte_swap.ts` — a module hook that replaces only the parse
 * phase, so both sides share every other module of one Svelte instance and differ by the AST
 * alone. tsv's side is this checkout's build: the `corpus`-profile N-API addon behind the npm
 * facade's `parse_svelte` (a panic is caught and reported, never an abort).
 *
 * That is the check tsv's AST divergences from Svelte's (`docs/conformance_svelte.md`) rest on:
 * every divergence the compiler can see — key order, `Nth.selector`, the one import/export
 * shape, comments attached once, `loc` on nodes Svelte synthesizes — is claimed
 * compile-neutral, and a divergence that moves the output is a bug in tsv or in that claim.
 *
 * **Verdicts** per file and target (`lib/compile_via_tsv_grade.ts`): `identical` (JS and CSS
 * byte for byte); `cosmetic` (the JS differs only in what the compile harness's canonical
 * reprint erases, or in comment position — `tsv_debug compile_parity --stdin`); `differs`,
 * `css_differs`; `swapped_fails` / `stock_fails` (one side compiles, the other refuses);
 * `both_fail` (one code, or tsv's parse failure against Svelte's) and `both_fail_differently`
 * (the swapped side past tsv's parse with another code); `panic`. A finding (`FINDINGS`) fails
 * the run. `both_fail` never does: the swap reports every tsv parse failure as
 * `js_parse_error`, Svelte's specific codes being the adapter's known non-goal.
 *
 * **Corpus**: `tests/fixtures_compile` plus every `.svelte` file of the `../corpora` snapshot's
 * placed collections (`COLLECTIONS` in `lib/corpus_collections.ts`); positional paths (files or directories)
 * replace it, for a narrowed run.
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
	type ParityReply,
	resolve_js_differs,
	type Verdict,
	VERDICTS,
	warnings_differ
} from './lib/compile_via_tsv_grade.ts';
import { CORPORA_COLLECTIONS, is_collection_path } from './lib/corpora.ts';
import { CorpusLoader, DirectoryLoader } from './lib/corpus.ts';
import { is_tsv_crash } from './lib/divergence/panic_errors.ts';
import { first_line } from './lib/error_text.ts';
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
 * runes mode, external CSS, a fixed `cssHash` and filename, so a compile is deterministic.
 */
export const COMPILE_OPTIONS = {
	filename: 'input.svelte',
	dev: false,
	runes: true,
	css: 'external',
	cssHash: (): string => 'svelte-tsvhash'
} as const;

/** One file's non-`identical` grade for one target. */
export interface FileGrade {
	path: string;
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
	/** List every `cosmetic` and `both_fail` file too, not only the findings. */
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

	const compile_side = (source: string, target: Target, swapped: boolean): CompileOutcome => {
		svelte_swap.parse_svelte = swapped ? parse_svelte : null;
		try {
			const result = compile(source, { ...COMPILE_OPTIONS, generate: target });
			return {
				ok: true,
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

	const counts = new Map<Target, Map<Verdict, number>>(
		TARGETS.map((t) => [t, new Map(VERDICTS.map((v) => [v, 0]))])
	);
	const graded: FileGrade[] = [];
	let warnings_differing = 0;
	let both_fail_parse_codes = 0;
	const failures: string[] = [];

	for (const file of files) {
		for (const target of TARGETS) {
			const stock = compile_side(file.content, target, false);
			const swapped = compile_side(file.content, target, true);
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
			const by_verdict = counts.get(target)!;
			by_verdict.set(verdict, by_verdict.get(verdict)! + 1);
			if (verdict !== 'identical') {
				graded.push({
					path: file.path,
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
	}

	try {
		await parity.close();
	} catch (e) {
		failures.push(first_line(e));
	}
	if (files.length === 0) failures.push('the corpus is empty — nothing was compiled');
	const swapped_compiles = files.length * TARGETS.length;
	if (tsv_parses !== swapped_compiles) {
		failures.push(
			`tsv parsed ${tsv_parses} time(s) over ${swapped_compiles} swapped compile(s) — the swap ` +
				"did not take, so the swapped side is not tsv's"
		);
	}

	print_report(counts, graded, { warnings_differing, both_fail_parse_codes }, args.verbose);
	const findings = graded.filter((g) => FINDINGS.has(g.verdict));
	const seconds = ((performance.now() - started) / 1000).toFixed(1);
	console.log(`${files.length} file(s) × ${TARGETS.length} targets — ${seconds}s`);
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

/** The per-target verdict table, then the non-identical files. */
function print_report(
	counts: ReadonlyMap<Target, ReadonlyMap<Verdict, number>>,
	graded: readonly FileGrade[],
	notes: { warnings_differing: number; both_fail_parse_codes: number },
	verbose: boolean
): void {
	const width = Math.max(...VERDICTS.map((v) => v.length));
	console.log(`\n${''.padEnd(width)}  ${TARGETS.map((t) => t.padStart(7)).join('  ')}`);
	for (const verdict of VERDICTS) {
		const cells = TARGETS.map((t) => String(counts.get(t)!.get(verdict)!).padStart(7));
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
			`${FINDINGS.has(g.verdict) ? '✗' : '·'} ${g.verdict} [${g.target}] ${g.path}${why ? ` — ${why}` : ''}`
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
