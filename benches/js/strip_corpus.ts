/**
 * The strip corpus differential — `npm run strip:corpus`: tsv's source type strip
 * (`tsv_ts::strip`) against ts-blank-space over real code.
 *
 * **Corpus.** Every `.ts` / `.mts` / `.cts` file (`.svelte.ts` included) of the `gates` view's
 * snapshot tiers — the `../corpora` collections, pinned by tree id — less declaration files
 * (`.d.ts`, `.d.mts`, `.d.cts`), which are ambient: there is no JS to strip them to, and
 * blanking one leaves `export const x;`. Not the view's Prettier suites: they are formatter
 * fixtures rather than programs (redeclarations, multiple default exports, grammar errors tsc
 * reports from its checker), so whether a strip of one is valid JS, or refused, says nothing
 * about the strip. Not the `robustness` view: its live working trees are unpinned, and the
 * counts here are pinned.
 *
 * **tsv's side** is one `tsv_debug strip --stdin` process (the `--profile corpus` build
 * `npm run build:check` makes, so a panic is caught and answered as one), which also grades
 * what needs tsv to grade: the position contract and idempotence (the command's module doc,
 * `crates/tsv_debug/src/cli/commands/strip.rs`).
 *
 * **Per file**, failing the run:
 *
 * - a panic, a tsv parse error, or a contract / idempotence finding — never accepted;
 * - TypeScript's parser reporting a diagnostic, since ts-blank-space then grades nothing;
 * - an output that is not a JS module under oxc-parser in JS mode, semantic errors included;
 * - an output that is not ts-blank-space's byte for byte (the fixtures' derivation:
 *   `lib/strip_oracle.ts`, ts-blank-space itself on a file holding no CR, U+2028 or U+2029);
 * - a refusal ts-blank-space does not make, or one it makes that tsv does not, or the two
 *   records (kind and span) differing.
 *
 * The last three take an `ACCEPTED` entry below, each naming the file, the check, and why
 * tsv's answer stands. **The run** also fails on an accepted entry that no longer fires, on
 * an empty corpus, on a snapshot with uncommitted changes, and on a count off its pin (`lib/strip_corpus_pins.txt`).
 *
 * Takes no argument but `--update`, which rewrites the pins file from the run: the whole corpus
 * strips in seconds, so every run is a full one. To look at one file, `tsv_debug strip <path>`.
 *
 * Runs under Node (`benches/js/roots/strip_corpus.ts`, which binds the program): its reach is
 * the corpus and the harness's `node_modules`, read through the corpus loader and the
 * preflight, which Bun's bench shares and so stay on `node:*`, and the checkout's
 * `target/corpus/tsv_debug` and `git` (`StripCorpusDeps`). It writes nothing but, under
 * `--update`, the pins file.
 *
 * @module
 */

import { relative, resolve } from 'node:path';

import { check_node_modules } from './lib/check_node_modules.ts';
import { CORPORA_COLLECTIONS, is_collection_path } from './lib/corpora.ts';
import { check_corpora_snapshot } from './lib/corpora_snapshot.ts';
import { CorpusLoader, log_unplaced_collections } from './lib/corpus.ts';
import { CorpusPinTally, grade_corpus_pins, type PinsFile } from './lib/corpus_pins.ts';
import type { StampGit } from './lib/harvest_stamp.ts';
import { type TsvDebugProgram, TsvDebugServer } from './lib/tsv_debug_server.ts';

/** What `run_strip_corpus` reaches beyond the corpus loader's reads. */
export interface StripCorpusDeps {
	/** Makes the checkout's `target/corpus/tsv_debug`, called once its freshness guard passed. */
	open_tsv_debug: () => TsvDebugProgram;
	/** `git` in the checkout, asked whether the snapshot is as committed. */
	git: StampGit;
	/** `STRIP_PINS_FILE`; written only by `--update`. */
	pins: PinsFile;
}

/** The per-collection count pins (`lib/corpus_pins.ts`), rewritten by `--update`. */
const STRIP_PINS_FILE = 'benches/js/lib/strip_corpus_pins.txt';
const STRIP_PINS_UPDATE = 'npm run strip:corpus -- --update';

/** A check an `ACCEPTED` entry can excuse. */
type AcceptedCheck = 'output' | 'refusal' | 'js';

/**
 * The reviewed departures: one file (relative to `../corpora/collections`), the check that
 * fires on it, and why tsv's answer stands. Each must still fire, or the run fails.
 */
const ACCEPTED: ReadonlyArray<{ path: string; check: AcceptedCheck; why: string }> = [
	{
		path: 'language-tools/packages/language-server/src/plugins/typescript-go/types.ts',
		check: 'js',
		why:
			're-exports two `import type` bindings with a plain `export { … }`, which tsc rejects ' +
			'under `verbatimModuleSyntax` (TS1448): erasure keeps the export of a binding that no ' +
			'longer exists, as ts-blank-space and Node do — the input is not erasable TypeScript'
	}
];

/** Strippable TypeScript; a declaration file is not. */
const STRIPPABLE = /\.[cm]?ts$/;
const DECLARATION = /\.d\.[cm]?ts$/;

/** One reply line of `tsv_debug strip --stdin`. */
type StripReply =
	| { code: string; findings: Array<string> }
	| { refusal: string }
	| { error: string }
	| { panic: string };

/**
 * The differential over the whole corpus, printing its report, or with `--update` also rewriting
 * the pins file from it.
 * @returns the exit code: `1` on any failure, `2` on an unknown argument, else `0`
 */
export async function run_strip_corpus(
	deps: StripCorpusDeps,
	args: ReadonlyArray<string> = []
): Promise<number> {
	const update = args.includes('--update');
	const unknown = args.filter((arg) => arg !== '--update');
	if (unknown.length > 0) {
		console.error(`unknown argument(s) ${unknown.join(' ')} — strip:corpus takes [--update]`);
		return 2;
	}
	if (!(await check_corpora_snapshot(deps.git, { update }))) return 1;
	await check_node_modules();
	const server = await TsvDebugServer.start<{ source: string }, StripReply>(
		'strip',
		deps.open_tsv_debug
	);
	// dynamic, so a missing node_modules reports through the preflight above
	const { derive, js_parse_failure, ORACLE_VERSIONS } = await import('./lib/strip_oracle.ts');

	const started = performance.now();
	const collections_root = resolve(CORPORA_COLLECTIONS);
	const files = (
		await new CorpusLoader('gates', { only: is_collection_path }).load(() => {})
	).filter((f) => STRIPPABLE.test(f.path) && !DECLARATION.test(f.path));

	console.log(
		`strip corpus: tsv_ts::strip vs ts-blank-space ${ORACLE_VERSIONS.ts_blank_space} ` +
			`(typescript ${ORACLE_VERSIONS.typescript}); JS guard oxc-parser ` +
			`${ORACLE_VERSIONS.oxc_parser}; ${files.length} file(s) from ${CORPORA_COLLECTIONS}`
	);
	await log_unplaced_collections();

	const failures: Array<string> = [];
	const tally = new CorpusPinTally(['files', 'refusals'] as const);
	const accepted_fired = new Set<string>();
	const refusal_kinds = new Map<string, number>();
	let outputs = 0;
	let changed = 0;
	let refusals = 0;

	for (const file of files) {
		const path = relative(collections_root, file.path);
		const counts = tally.see(file.source!, file.language);
		counts.files++;
		// a lone surrogate has no UTF-8 spelling, so both sides read the replaced string
		const source = file.content.toWellFormed();
		let reply: StripReply;
		try {
			reply = await server.ask({ source });
		} catch (e) {
			console.error(`✗ ${e instanceof Error ? e.message : e}, on ${path}`);
			server.kill();
			return 1;
		}
		const fail = (check: AcceptedCheck | null, message: string): void => {
			const key = `${check}\t${path}`;
			if (check !== null && ACCEPTED.some((a) => a.check === check && a.path === path)) {
				accepted_fired.add(key);
				return;
			}
			failures.push(`${path}: ${message}`);
		};

		if ('panic' in reply) {
			fail(null, `tsv panicked: ${reply.panic}`);
			continue;
		}
		if ('error' in reply) {
			fail(null, `tsv's parser rejects it: ${reply.error.split('\n')[0]}`);
			continue;
		}
		let theirs;
		try {
			theirs = derive(source);
		} catch (e) {
			fail(null, `ts-blank-space cannot grade it: ${e instanceof Error ? e.message : e}`);
			continue;
		}

		if ('refusal' in reply) {
			refusals++;
			counts.refusals++;
			const kind = reply.refusal.split('\t')[0]!;
			refusal_kinds.set(kind, (refusal_kinds.get(kind) ?? 0) + 1);
			if (!('refusal' in theirs)) {
				fail('refusal', `tsv refuses (${reply.refusal.trim()}), ts-blank-space strips it`);
			} else if (theirs.refusal !== reply.refusal) {
				fail(
					'refusal',
					`tsv refuses ${reply.refusal.trim()}, ts-blank-space ${theirs.refusal.trim()}`
				);
			}
			continue;
		}

		outputs++;
		if (reply.code !== source) changed++;
		for (const finding of reply.findings) fail(null, finding);
		const invalid = js_parse_failure(reply.code, file.path);
		if (invalid !== null) fail('js', `the output is not a JS module: ${invalid}`);
		if ('refusal' in theirs) {
			fail('refusal', `ts-blank-space refuses (${theirs.refusal.trim()}), tsv strips it`);
		} else if (theirs.code !== reply.code) {
			fail('output', `differs from ts-blank-space: ${first_difference(theirs.code, reply.code)}`);
		}
	}

	try {
		await server.close();
	} catch (e) {
		failures.push(e instanceof Error ? e.message : String(e));
	}

	if (files.length === 0) failures.push('the corpus is empty — nothing was graded');
	for (const a of ACCEPTED) {
		if (!accepted_fired.has(`${a.check}\t${a.path}`)) {
			failures.push(`stale ACCEPTED entry (${a.check}) ${a.path}: it no longer fires`);
		}
	}

	const kinds = [...refusal_kinds].map(([kind, n]) => `${kind} ${n}`).join(', ');
	const seconds = ((performance.now() - started) / 1000).toFixed(1);
	console.log(
		`${files.length} file(s): ${outputs} stripped (${changed} changed), ${refusals} refused` +
			(kinds ? ` (${kinds})` : '') +
			`, ${accepted_fired.size} accepted departure(s) — ${seconds}s`
	);
	const pin_failures = await grade_corpus_pins({
		file: STRIP_PINS_FILE,
		pins: deps.pins,
		update_command: STRIP_PINS_UPDATE,
		tally,
		update,
		update_blockers: failures.length > 0 ? [`the run has ${failures.length} failure(s)`] : [],
		stats: (language) =>
			language === 'typescript' ? { files: files.length, refusals } : { files: 0, refusals: 0 }
	});
	if (pin_failures.length > 0) {
		failures.push(
			`pinned counts (${STRIP_PINS_FILE}; docs/gate_counts.md §Update ritual):\n    ${pin_failures.join('\n    ')}\n` +
				`  If deliberate, re-pin with \`${STRIP_PINS_UPDATE}\`.`
		);
	}
	if (failures.length > 0) {
		console.error(`\n✗ ${failures.length} failure(s):`);
		for (const f of failures) console.error(`  ${f}`);
		return 1;
	}
	console.log('✓ tsv strips the corpus as ts-blank-space does, but for the accepted departures');
	return 0;
}

/** The first line where `actual` departs from `expected`, both escaped. */
function first_difference(expected: string, actual: string): string {
	const a = expected.split('\n');
	const b = actual.split('\n');
	for (let i = 0; i < Math.max(a.length, b.length); i++) {
		if (a[i] !== b[i]) {
			return `line ${i + 1}: ts-blank-space ${JSON.stringify(a[i] ?? '')}, tsv ${JSON.stringify(b[i] ?? '')}`;
		}
	}
	return 'the outputs differ';
}
