/**
 * The compile bench's pre-flight process (`bench_compile.ts` starts it once, before any
 * row is timed).
 *
 * It loads the perf view's `.svelte` files and the bench's Svelte with tsv's parse swapped in
 * (`lib/svelte_swap.ts`, installed before any compiler module loads, so one process can run
 * the stock and the swapped rows alike), runs every row of every group once per file
 * untimed, and for each group writes the one file set its rows are timed on: the files no
 * row of the group failed (the harness's intersection rule, `intersect_accepted`). Then it
 * exits, so the timed rows run on a machine that holds neither the corpus nor both sides.
 *
 * What it reports beside the plan: the files each group dropped and why, and, for the
 * `compile()` groups, the files whose output differs between the two sides — the swapped
 * compile emits different JS there, so its row does different work (`npm run compile:via-tsv`
 * is the check that grades those differences).
 *
 * @module
 */

import { writeFileSync } from 'node:fs';
import { exit } from 'node:process';
import { ALLOW_MISSING, FILE_FILTER, MAX_FILES_PER_LANGUAGE } from './lib/bench_config.ts';
import {
	type ChildSpec,
	file_set_digest,
	read_child_spec,
	write_child_result
} from './lib/bench_protocol.ts';
import { suppress_stderr_noise } from './lib/bench_sweep.ts';
import {
	type CorpusRepoRef,
	CorpusLoader,
	type CorpusSource,
	corpus_file_origin_resolver
} from './lib/corpus.ts';
import { detect_corpus_snapshot, enrich_source_repos } from './lib/corpus_repos.ts';
import { first_line } from './lib/error_text.ts';
import {
	COMPILE_GROUPS,
	type CompileGroup,
	type CompileRowName,
	type CompileRowTask,
	type DroppedFile,
	init_compile_row_task,
	intersect_accepted
} from './lib/svelte_compile.ts';
import type { SourceFile } from './lib/types.ts';

/** The compile pre-flight's spec. */
export interface CompilePreflightSpec extends ChildSpec {
	/** The run's scratch directory, where the file sets are written. */
	run_dir: string;
	/** The Svelte package directory every row compiles with. */
	svelte_dir: string;
}

/** One row as pre-flight ran it. */
export interface CompilePreflightRow {
	name: CompileRowName;
	/** Files the row accepted, of the group's candidates. */
	accepted: number;
	/** Wall ms of the row's one cold sweep over the group's KEPT set — what prices its deadline. */
	preflight_ms: number;
}

/** One group as pre-flight planned it. */
export interface CompilePreflightGroup {
	name: string;
	operation: CompileGroup['operation'];
	compile_options: CompileGroup['compile_options'];
	rows: CompilePreflightRow[];
	/** The timed set's file (a JSON array of `SourceFile`), shared by the group's rows. */
	file_set: string;
	/** Files and UTF-8 bytes in the timed set. */
	files: number;
	bytes: number;
	/** `file_set_digest` of the timed set. */
	digest: string;
	/** The files the intersection left out, each with its failing rows' errors. */
	dropped: DroppedFile[];
	/**
	 * For a `compile()` group: kept files whose `js.code` or `css.code` differs between
	 * `svelte` and `svelte+tsv`, and up to five of their paths. `null` for the parse group,
	 * whose two ASTs differ by design (the adapter keeps `loc` on every JS node tsv's wire
	 * gives one, `docs/conformance_svelte.md`).
	 */
	output_mismatch: { count: number; examples: string[] } | null;
}

/** What the compile pre-flight hands the orchestrator. */
export interface CompilePreflightResult {
	/** `.svelte` files and bytes the run measures, after `BENCH_FILTER` / `BENCH_LIMIT`. */
	files: number;
	bytes: number;
	/** `.svelte` files in the perf view before the filter and limit. */
	total_files: number;
	corpus_sources: CorpusSource[];
	corpus_snapshot: CorpusRepoRef | null;
	groups: CompilePreflightGroup[];
}

const spec = read_child_spec<CompilePreflightSpec>();

// before any compiler loads — see `suppress_stderr_noise`
suppress_stderr_noise();

console.log('Loading corpus (perf view, .svelte only)...');
const loader = new CorpusLoader('perf', {
	// an absent entry that could hold Svelte refuses the run; one that cannot is skipped
	missing: ALLOW_MISSING ? 'tolerate' : { complete_for: 'svelte' }
});
const candidates: SourceFile[] = [];
for await (const file of loader.stream()) {
	if (file.language === 'svelte' && file.path.endsWith('.svelte')) candidates.push(file);
}
await enrich_source_repos(loader.sources);

// Third-party only: the author's own collections are the native addon's PGO training input,
// held out of the perf view. The view's placement guarantees it; this refuses a run where it
// stopped holding, since a compile row over training input would flatter tsv's side.
const origin_of = await corpus_file_origin_resolver();
const not_third_party = candidates.filter((f) => origin_of(f) !== 'third_party');
if (not_third_party.length > 0) {
	console.error(
		`✗ ${not_third_party.length} perf-view .svelte file(s) are not from a third-party collection ` +
			`(first: ${not_third_party[0].path}) — the compile bench measures third-party code only`
	);
	exit(1);
}

const filter = FILE_FILTER;
const filtered = filter ? candidates.filter((f) => f.path.includes(filter)) : candidates;
const files =
	MAX_FILES_PER_LANGUAGE !== undefined ? filtered.slice(0, MAX_FILES_PER_LANGUAGE) : filtered;
const bytes = files.reduce((sum, f) => sum + f.bytes, 0);
console.log(
	`Corpus: ${files.length}${files.length === candidates.length ? '' : ` of ${candidates.length}`} ` +
		`.svelte files (${(bytes / 1024).toFixed(0)} KiB)`
);
if (files.length === 0) {
	const cause = [
		FILE_FILTER !== undefined ? `BENCH_FILTER=${FILE_FILTER} matched no path` : null,
		MAX_FILES_PER_LANGUAGE !== undefined ? `BENCH_LIMIT=${MAX_FILES_PER_LANGUAGE}` : null
	].filter((c) => c !== null);
	console.error(
		`✗ Empty corpus — nothing to measure${cause.length > 0 ? `: ${cause.join(', ')}` : ''}.`
	);
	exit(1);
}

/** Run one row over `files`, returning each output (`undefined` where it threw) and the failures. */
const sweep = (
	task: CompileRowTask,
	over: ReadonlyArray<SourceFile>
): { outputs: unknown[]; failures: Map<string, string> } => {
	const outputs: unknown[] = [];
	const failures = new Map<string, string>();
	for (const file of over) {
		try {
			outputs.push(task.run(file.content));
		} catch (e) {
			outputs.push(undefined);
			failures.set(file.path, first_line(e));
		}
	}
	return { outputs, failures };
};

/** The compiled output's text, for the two sides' parity — `js.code` and `css.code`. */
const compiled_text = (result: unknown): string => {
	const r = result as { js?: { code?: string }; css?: { code?: string } | null };
	return `${r.js?.code ?? ''}\u0000${r.css?.code ?? ''}`;
};

const groups: CompilePreflightGroup[] = [];
for (const group of COMPILE_GROUPS) {
	console.log(`\n▶ ${group.name}`);
	const tasks = new Map<CompileRowName, CompileRowTask>();
	for (const name of group.rows) {
		tasks.set(
			name,
			await init_compile_row_task(
				{
					operation: group.operation,
					language: 'svelte',
					name,
					svelte_dir: spec.svelte_dir
				},
				{ install_swap: true }
			)
		);
	}
	const failures = new Map<CompileRowName, Map<string, string>>();
	const outputs = new Map<CompileRowName, unknown[]>();
	for (const [name, task] of tasks) {
		const swept = sweep(task, files);
		failures.set(name, swept.failures);
		outputs.set(name, swept.outputs);
	}
	const { kept, dropped } = intersect_accepted(
		files.map((f) => f.path),
		failures
	);
	const kept_set = new Set(kept);
	const kept_files = files.filter((f) => kept_set.has(f.path));

	let output_mismatch: CompilePreflightGroup['output_mismatch'] = null;
	if (group.compile_options !== null) {
		const stock = outputs.get('svelte')!;
		const swapped = outputs.get('svelte+tsv')!;
		const examples: string[] = [];
		let count = 0;
		files.forEach((file, i) => {
			if (!kept_set.has(file.path)) return;
			if (compiled_text(stock[i]) !== compiled_text(swapped[i])) {
				count++;
				if (examples.length < 5) examples.push(file.path);
			}
		});
		output_mismatch = { count, examples };
	}

	// One more sweep per row over the kept set alone, timed: what a timed row's sweep costs
	// cold, which prices its deadline (`row_deadline_ms`).
	const rows: CompilePreflightRow[] = [];
	for (const [name, task] of tasks) {
		const start = performance.now();
		sweep(task, kept_files);
		rows.push({
			name,
			accepted: files.length - failures.get(name)!.size,
			preflight_ms: performance.now() - start
		});
	}

	const file_set = `${spec.run_dir}/${group.operation}.files.json`;
	writeFileSync(file_set, JSON.stringify(kept_files));
	const kept_bytes = kept_files.reduce((sum, f) => sum + f.bytes, 0);
	groups.push({
		name: group.name,
		operation: group.operation,
		compile_options: group.compile_options,
		rows,
		file_set,
		files: kept_files.length,
		bytes: kept_bytes,
		digest: file_set_digest(kept_files),
		dropped,
		output_mismatch
	});
	for (const row of rows) {
		console.log(`  ${row.name}: ${row.accepted}/${files.length} accepted`);
	}
	if (dropped.length > 0) console.log(`  dropped from every row: ${dropped.length}`);
	if (output_mismatch !== null && output_mismatch.count > 0) {
		console.log(`  output differs between the sides: ${output_mismatch.count} file(s)`);
	}
	if (kept_files.length === 0) {
		console.error(`✗ ${group.name}: no file is accepted by every row — nothing to time`);
		exit(1);
	}
}

const result: CompilePreflightResult = {
	files: files.length,
	bytes,
	total_files: candidates.length,
	corpus_sources: loader.sources.filter((s) => s.by_language.svelte > 0),
	corpus_snapshot: (await detect_corpus_snapshot(loader.sources)) ?? null,
	groups
};
write_child_result(spec, result);
exit(0);
