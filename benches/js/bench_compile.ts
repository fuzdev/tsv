/**
 * The compile bench: stock Svelte's compiler against the svelte-tsv fork's, whose parse phase
 * is tsv's (`@fuzdev/tsv/parse`) plus a JS adapter. On demand and Node only — never a leg of
 * `bench`, `bench:perf` or `check`, and nothing tsv.fuz.dev reads.
 *
 * ```bash
 * npm run bench:compile [-- --save-report]
 * ```
 *
 * The process model is the bench's own (benches/js/CLAUDE.md §Process model): this
 * orchestrator holds no compiler and no corpus; one pre-flight process
 * (`bench_compile_preflight.ts`) runs every row once per file and writes each group's
 * intersected file set; then every row of every pass is timed in a fresh process of its own
 * (`bench_row.ts`, which loads one side's compiler), the passes rotating each group's rows
 * (`pass_order`) and pooled as the bench pools them (`lib/bench_pool.ts`), with the same
 * stability readings. Separate processes are what make the two sides comparable at all: two
 * sequential runs of identical code in one process have drifted by double.
 *
 * Refuses to run unless the two sides are the same Svelte release (`check_side_versions`).
 * The report is `results/report.compile.node.{json,md}` (a full run, or `--save-report`) plus a
 * timestamped pair, which every run writes.
 *
 * @module
 */

declare global {
	var gc: (() => void) | undefined;
}

import { execFileSync } from 'node:child_process';
import { mkdirSync, rmSync } from 'node:fs';
import { writeFile } from 'node:fs/promises';
import process, { argv, exit, pid } from 'node:process';
import type { CompilePreflightGroup, CompilePreflightResult } from './bench_compile_preflight.ts';
import {
	BenchChildError,
	type ChildScript,
	kill_running_child,
	PREFLIGHT_DEADLINE_MS,
	run_bench_child
} from './lib/bench_child.ts';
import {
	BENCH_DURATION,
	BENCH_GC,
	BENCH_PASSES,
	BENCH_WARMUP,
	BENCH_WARMUP_MS,
	FILE_FILTER,
	IS_LIMITED,
	MAX_FILES_PER_LANGUAGE,
	PASS_MIN_ITERATIONS,
	RESULTS_DIR,
	RUNTIME
} from './lib/bench_config.ts';
import {
	pass_order,
	type ProcessNoise,
	row_deadline_ms,
	summarize_passes,
	summarize_process_noise,
	unstable_readings
} from './lib/bench_plan.ts';
import { clean_pass, pooled_stats } from './lib/bench_pool.ts';
import type { ChildSpec, RowResult, RowSpec } from './lib/bench_protocol.ts';
import type { CorpusRepoRef, CorpusSource } from './lib/corpus.ts';
import { current_machine, type Machine } from './lib/runtime.ts';
import {
	check_side_versions,
	COMPILE_BASELINE_ROW,
	COMPILE_FILENAME,
	type CompileRowName,
	missing_sides,
	read_svelte_side,
	row_side,
	type SvelteSide,
	svelte_tsv_paths,
	svelte_tsv_setup_hint,
	TSV_ROOT
} from './lib/svelte_compile.ts';

/** The compile report's own schema version, apart from the perf reports'. */
const COMPILE_REPORT_SCHEMA_VERSION = 1;

const REPORT_TAG = `compile.${RUNTIME}`;

//
// Arguments and preconditions
//

const args = argv.slice(2);
const unknown_args = args.filter((a) => a !== '--save-report');
if (unknown_args.length > 0) {
	console.error(`Unknown argument(s): ${unknown_args.join(' ')} (accepted: --save-report)`);
	exit(2);
}
const save_report = !IS_LIMITED || args.includes('--save-report');

if (RUNTIME !== 'node') {
	console.error(
		`bench:compile runs under Node only (this is ${RUNTIME}): the fork parses through ` +
			'`@fuzdev/tsv`, a Node native addon'
	);
	exit(1);
}

const paths = svelte_tsv_paths(TSV_ROOT);
const missing = missing_sides(paths);
if (missing.length > 0) {
	console.error(
		`✗ The svelte-tsv checkout or its stock worktree is missing or not installed:\n` +
			missing.map((m) => `  ${m}`).join('\n') +
			`\n\nSet it up as the fork's README documents (tsv-fork/README.md §The difference analysis):\n` +
			svelte_tsv_setup_hint(paths)
	);
	exit(1);
}

const sides_at_start = {
	stock: read_svelte_side('stock', paths.stock),
	fork: read_svelte_side('fork', paths.fork)
};
const version_error = check_side_versions(sides_at_start.stock, sides_at_start.fork);
if (version_error !== null) {
	console.error(`✗ ${version_error}`);
	exit(1);
}

const describe_side = (s: SvelteSide): string =>
	`svelte ${s.version} @ ${s.commit?.slice(0, 10) ?? '(no git)'}${s.dirty ? ' (dirty)' : ''}` +
	(s.tsv_version === null ? '' : `, @fuzdev/tsv ${s.tsv_version}`) +
	` — ${s.package_dir}`;
console.log('Compile bench (Node)');
console.log(`  stock: ${describe_side(sides_at_start.stock)}`);
console.log(`  fork:  ${describe_side(sides_at_start.fork)}`);
for (const side of [sides_at_start.stock, sides_at_start.fork]) {
	if (side.dirty) {
		console.log(`  ⚠ ${side.side}: packages/svelte has uncommitted changes`);
	}
}
if (typeof globalThis.gc !== 'function') {
	console.log('  ⚠ started without --expose-gc: the rows cannot settle their heaps before warmup');
}

//
// The run's scratch directory and its children (as `bench.ts` runs them)
//

const RUN_DIR = `${RESULTS_DIR}/.run-${REPORT_TAG}-${pid}`;
let keep_run_dir = false;
const exit_hangs: string[] = [];

rmSync(RUN_DIR, { recursive: true, force: true });
mkdirSync(RUN_DIR, { recursive: true });
process.on('exit', () => {
	kill_running_child();
	if (!keep_run_dir) rmSync(RUN_DIR, { recursive: true, force: true });
});
process.on('SIGINT', () => exit(130));
process.on('SIGTERM', () => exit(143));

const run_started = new Date().toISOString();
const tsv_commit = (() => {
	try {
		return execFileSync('git', ['-C', TSV_ROOT, 'rev-parse', 'HEAD'], {
			encoding: 'utf8',
			stdio: ['ignore', 'pipe', 'ignore']
		})
			.trim()
			.slice(0, 8);
	} catch {
		return null;
	}
})();

/** Start one child and return what it reported, or end the run (`bench.ts` `run_child`). */
async function run_child<TResult>(
	script: ChildScript,
	spec: ChildSpec,
	spec_path: string,
	label: string,
	deadline_ms: number
): Promise<TResult> {
	try {
		const { result, exit_hung } = await run_bench_child<TResult>(
			script,
			spec,
			spec_path,
			RUN_DIR,
			label,
			deadline_ms
		);
		if (exit_hung) {
			exit_hangs.push(label);
			console.log(`  ⚠ ${label} reported, then hung on exit and was killed — its result stands`);
		}
		return result;
	} catch (e) {
		console.error(`\n✗ ${e instanceof Error ? e.message : String(e)}`);
		if (e instanceof BenchChildError) {
			keep_run_dir = true;
			console.error(
				`  re-run it alone (from the repo root, with this run's BENCH_* environment):\n` +
					`    ${e.command}\n` +
					`  ${RUN_DIR} is kept for that; \`npm run bench:clean\` removes it`
			);
		}
		return exit(1);
	}
}

//
// Pre-flight
//

const preflight = await run_child<CompilePreflightResult>(
	'bench_compile_preflight.ts',
	{
		result_path: `${RUN_DIR}/preflight.result.json`,
		run_dir: RUN_DIR,
		package_dirs: { stock: paths.stock, fork: paths.fork }
	} as ChildSpec,
	`${RUN_DIR}/preflight.spec.json`,
	'pre-flight',
	PREFLIGHT_DEADLINE_MS
);

//
// Timed phase
//

/** One row's pooled result. */
interface CompileRowReport {
	name: CompileRowName;
	side: 'stock' | 'fork';
	mean_ns: number;
	/** The row's mean over the baseline row's — below 1 is faster than stock. */
	relative_to_baseline: number;
	/** Stock's mean over this row's: how many times faster than stock (above 1 is faster). */
	speedup_vs_baseline: number;
	mb_per_second: number;
	files_per_second: number;
	cv: number;
	cv_raw: number | null;
	drift: number | null;
	passes: number;
	pass_mean_ns: number[];
	pass_spread: number;
	raw_sample_size: number;
	warmup_iterations: number;
	settled_heap_bytes: number;
	/** The readings past the harness's stability thresholds (`unstable_readings`); empty when stable. */
	unstable: number[];
	preflight_accepted: number;
}

/** One group's report. */
interface CompileGroupReport {
	name: string;
	compile_options: CompilePreflightGroup['compile_options'];
	files_iterated: number;
	bytes_iterated: number;
	files_iterated_digest: string;
	dropped: CompilePreflightGroup['dropped'];
	output_mismatch: CompilePreflightGroup['output_mismatch'];
	rows: CompileRowReport[];
}

let row_processes = 0;
const all_pass_means: number[][] = [];
const group_reports: CompileGroupReport[] = [];

const pass_min_iterations = PASS_MIN_ITERATIONS;

const format_ms = (ns: number): string => `${(ns / 1e6).toFixed(2)} ms`;

for (const group of preflight.groups) {
	console.log(`\n▶ ${group.name} (${group.files} files)`);
	const by_row = new Map<CompileRowName, RowResult[]>(group.rows.map((r) => [r.name, []]));
	for (let pass = 0; pass < BENCH_PASSES; pass++) {
		console.log(`  pass ${pass + 1}/${BENCH_PASSES}`);
		const order = pass_order(group.rows, pass, BENCH_PASSES);
		for (let i = 0; i < order.length; i++) {
			const row = order[i];
			const id = row_processes++;
			const spec: RowSpec = {
				result_path: `${RUN_DIR}/row_${id}.result.json`,
				row: {
					operation: group.operation,
					language: 'svelte',
					name: row.name,
					package_dir: row_side(row.name) === 'stock' ? paths.stock : paths.fork
				},
				task_options: {},
				file_set: group.file_set,
				files_digest: group.digest,
				script_only: [],
				duration_ms: BENCH_DURATION,
				warmup_iterations: BENCH_WARMUP,
				warmup_ms: BENCH_WARMUP_MS,
				min_iterations: pass_min_iterations,
				gc_each_iteration: BENCH_GC,
				// the compilers are source, not a build: no artifact to re-check per pass
				artifacts: []
			};
			const result = await run_child<RowResult>(
				'bench_row.ts',
				spec,
				`${RUN_DIR}/row_${id}.spec.json`,
				`${group.name}/${row.name} (pass ${pass + 1}/${BENCH_PASSES})`,
				row_deadline_ms({
					sweep_ms: row.preflight_ms,
					warmup_ms: spec.warmup_ms,
					warmup_iterations: spec.warmup_iterations,
					duration_ms: spec.duration_ms,
					min_iterations: spec.min_iterations
				})
			);
			by_row.get(row.name)!.push(result);
			const { cleaned_ns } = clean_pass(result.timings_ns);
			const mean = cleaned_ns.reduce((a, b) => a + b, 0) / cleaned_ns.length;
			console.log(`    [${i + 1}/${order.length}] ${row.name}: ${format_ms(mean)} a sweep`);
		}
	}

	const pooled = group.rows.map((row) => {
		const passes = by_row.get(row.name)!;
		const cleaned = passes.map((p) => clean_pass(p.timings_ns));
		const summary = summarize_passes(cleaned);
		const stats = pooled_stats(
			summary,
			cleaned.flatMap((p) => p.outliers_ns)
		);
		all_pass_means.push(summary.pass_mean_ns);
		return { row, passes, summary, stats };
	});
	const baseline = pooled.find((p) => p.row.name === COMPILE_BASELINE_ROW)!;
	const rows: CompileRowReport[] = pooled.map(({ row, passes, summary, stats }) => {
		const sweeps_per_second = 1e9 / stats.mean_ns;
		return {
			name: row.name,
			side: row_side(row.name),
			mean_ns: stats.mean_ns,
			relative_to_baseline: stats.mean_ns / baseline.stats.mean_ns,
			speedup_vs_baseline: baseline.stats.mean_ns / stats.mean_ns,
			mb_per_second: (sweeps_per_second * group.bytes) / 1e6,
			files_per_second: sweeps_per_second * group.files,
			cv: stats.cv,
			cv_raw: summary.cv_raw,
			drift: summary.drift,
			passes: passes.length,
			pass_mean_ns: summary.pass_mean_ns,
			pass_spread: summary.pass_spread,
			raw_sample_size: summary.timings_ns.length,
			warmup_iterations: Math.min(...passes.map((p) => p.warmup_iterations)),
			settled_heap_bytes: passes.map((p) => p.settled_heap_bytes).sort((a, b) => a - b)[
				Math.floor(passes.length / 2)
			],
			unstable: unstable_readings({
				cv: stats.cv,
				cv_raw: summary.cv_raw,
				drift: summary.drift,
				pass_spread: passes.length > 1 ? summary.pass_spread : null,
				raw_samples_per_pass: summary.timings_ns.length / passes.length
			}),
			preflight_accepted: row.accepted
		};
	});
	group_reports.push({
		name: group.name,
		compile_options: group.compile_options,
		files_iterated: group.files,
		bytes_iterated: group.bytes,
		files_iterated_digest: group.digest,
		dropped: group.dropped,
		output_mismatch: group.output_mismatch,
		rows
	});
}

const process_noise: ProcessNoise | null = summarize_process_noise(all_pass_means);

// The sides as they stand now: a commit or an edit mid-run means the rows did not all
// measure the code the header names.
const sides_at_end = {
	stock: read_svelte_side('stock', paths.stock),
	fork: read_svelte_side('fork', paths.fork)
};
const sides_moved = (['stock', 'fork'] as const).filter(
	(k) =>
		sides_at_end[k].commit !== sides_at_start[k].commit ||
		sides_at_end[k].dirty !== sides_at_start[k].dirty
);
for (const k of sides_moved) {
	console.log(`  ⚠ the ${k} checkout changed during the run (commit or working-tree state)`);
}

//
// Report
//

/** The compile report's JSON. */
interface CompileReport {
	version: number;
	kind: 'compile';
	runtime: typeof RUNTIME;
	machine: Machine;
	timestamp: string;
	tsv_commit: string | null;
	sides: { stock: SvelteSide; fork: SvelteSide };
	/** Sides whose commit or working-tree state changed while the run was timing them. */
	sides_moved: string[];
	/** The filename every row passes `compile()` and `state.reset`. */
	filename: string;
	corpus: {
		view: 'perf';
		language: 'svelte';
		files: number;
		bytes: number;
		total_files: number;
		filter: string | null;
		limit: number | null;
		corpus_sources: CorpusSource[];
		corpus_snapshot: CorpusRepoRef | null;
	};
	protocol: {
		passes: number;
		duration_ms: number;
		warmup_iterations: number;
		warmup_ms: number;
		min_iterations: number;
		gc_each_iteration: boolean;
	};
	groups: CompileGroupReport[];
	process_noise: ProcessNoise | null;
	exit_hangs: string[];
}

const report: CompileReport = {
	version: COMPILE_REPORT_SCHEMA_VERSION,
	kind: 'compile',
	runtime: RUNTIME,
	machine: current_machine(),
	timestamp: run_started,
	tsv_commit,
	sides: sides_at_start,
	sides_moved: [...sides_moved],
	filename: COMPILE_FILENAME,
	corpus: {
		view: 'perf',
		language: 'svelte',
		files: preflight.files,
		bytes: preflight.bytes,
		total_files: preflight.total_files,
		filter: FILE_FILTER ?? null,
		limit: MAX_FILES_PER_LANGUAGE ?? null,
		corpus_sources: preflight.corpus_sources,
		corpus_snapshot: preflight.corpus_snapshot
	},
	protocol: {
		passes: BENCH_PASSES,
		duration_ms: BENCH_DURATION,
		warmup_iterations: BENCH_WARMUP,
		warmup_ms: BENCH_WARMUP_MS,
		min_iterations: pass_min_iterations,
		gc_each_iteration: BENCH_GC
	},
	groups: group_reports,
	process_noise,
	exit_hangs
};

const pct = (x: number | null): string => (x === null ? '—' : `${(x * 100).toFixed(1)}%`);

/** The report's markdown: a header, then a table per group and what each dropped. */
function render_markdown(r: CompileReport): string {
	const lines: string[] = [];
	const side_line = (s: SvelteSide): string =>
		`svelte ${s.version} @ \`${s.commit?.slice(0, 10) ?? 'no git'}\`${s.dirty ? ' (dirty)' : ''}` +
		(s.tsv_version === null ? '' : `, \`@fuzdev/tsv\` ${s.tsv_version}`);
	lines.push('# Svelte compile: stock vs svelte-tsv', '');
	lines.push(
		`- **Stock:** ${side_line(r.sides.stock)}`,
		`- **Fork:** ${side_line(r.sides.fork)}`,
		`- **Runtime:** node ${r.machine.runtime_version} on ${r.machine.cpu_model} (${r.machine.os}/${r.machine.arch})`,
		`- **tsv commit:** \`${r.tsv_commit ?? 'unknown'}\` · ${r.timestamp}`,
		`- **Corpus:** perf view, third-party \`.svelte\` only — ${r.corpus.files}` +
			(r.corpus.files === r.corpus.total_files ? '' : ` of ${r.corpus.total_files}`) +
			` files, ${(r.corpus.bytes / 1024).toFixed(0)} KiB` +
			(r.corpus.filter !== null ? `, filter \`${r.corpus.filter}\`` : '') +
			(r.corpus.limit !== null ? `, limit ${r.corpus.limit}` : '') +
			(r.corpus.corpus_snapshot ? ` · snapshot \`${r.corpus.corpus_snapshot.commit}\`` : ''),
		`- **Protocol:** ${r.protocol.passes} pass(es) a row, each a fresh process; ` +
			`${r.protocol.duration_ms} ms a pass, warmup ≥ ${r.protocol.warmup_iterations} sweeps and ≥ ${r.protocol.warmup_ms} ms`,
		`- **Isolation:** ` +
			(r.process_noise === null
				? 'one pass — no between-process noise reading'
				: `two processes of one row sat ${pct(r.process_noise.median)} apart at the median, ` +
					`${pct(r.process_noise.p95)} at p95 (${r.process_noise.pairs} pairs)`),
		''
	);
	if (r.sides_moved.length > 0) {
		lines.push(`> ⚠ The ${r.sides_moved.join(' and ')} checkout changed during the run.`, '');
	}
	lines.push(
		'`svelte` is stock, `svelte-tsv` the fork, and `tsv+locations` the one `parse_svelte(source, ' +
			"{locations: true})` call the fork's adapter makes — `svelte-tsv` minus it is the adapter. " +
			"The fork's `@fuzdev/tsv` is the published package its install resolves, not this checkout's build. " +
			"`× svelte` is stock's time over the row's: above 1 is faster than stock.",
		''
	);
	for (const g of r.groups) {
		lines.push(`## ${g.name}`, '');
		if (g.compile_options !== null) {
			lines.push(`\`compile(source, ${JSON.stringify(g.compile_options)})\``, '');
		} else {
			lines.push(
				'The parse phase alone: the internal `parse` (`phases/1-parse/index.js`) behind the ' +
					'`state.reset` `compile()` makes first.',
				''
			);
		}
		lines.push(
			'| Row | Mean sweep | × svelte | MB/s | Files/s | cv | Pass spread | Accepted |',
			'| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |'
		);
		for (const row of g.rows) {
			lines.push(
				`| ${row.name}${row.unstable.length > 0 ? ' ⚠' : ''} | ${format_ms(row.mean_ns)} | ` +
					`${row.speedup_vs_baseline.toFixed(2)} | ${row.mb_per_second.toFixed(2)} | ` +
					`${row.files_per_second.toFixed(0)} | ${pct(row.cv)} | ` +
					`${row.passes > 1 ? pct(row.pass_spread) : '—'} | ${row.preflight_accepted}/${r.corpus.files} |`
			);
		}
		lines.push('');
		lines.push(
			`Timed on ${g.files_iterated} files (${(g.bytes_iterated / 1024).toFixed(0)} KiB), ` +
				`digest \`${g.files_iterated_digest}\`.`
		);
		const adapter = g.rows.find((x) => x.name === 'svelte-tsv');
		const tsv = g.rows.find((x) => x.name === 'tsv+locations');
		if (adapter && tsv) {
			lines.push(
				`The adapter (\`svelte-tsv\` − \`tsv+locations\`): ${format_ms(adapter.mean_ns - tsv.mean_ns)} ` +
					`a sweep, ${pct((adapter.mean_ns - tsv.mean_ns) / adapter.mean_ns)} of the fork's parse.`
			);
		}
		if (g.output_mismatch !== null) {
			lines.push(
				g.output_mismatch.count === 0
					? 'Both sides compiled every timed file to the same JS and CSS.'
					: `**Output differs** between the sides on ${g.output_mismatch.count} timed file(s) ` +
							`(${g.output_mismatch.examples.map((p) => `\`${p}\``).join(', ')}` +
							`${g.output_mismatch.count > g.output_mismatch.examples.length ? ', …' : ''}).`
			);
		}
		if (g.dropped.length > 0) {
			lines.push('', `**Dropped from every row** (${g.dropped.length}):`, '');
			for (const d of g.dropped) {
				const why = Object.entries(d.errors)
					.map(([row, error]) => `${row}: ${error}`)
					.join('; ');
				lines.push(`- \`${d.path}\` — ${why}`);
			}
		}
		lines.push('');
	}
	const unstable = r.groups.flatMap((g) =>
		g.rows.filter((row) => row.unstable.length > 0).map((row) => `${g.name}/${row.name}`)
	);
	if (unstable.length > 0) {
		lines.push(
			'## Unstable rows',
			'',
			"Past the harness's thresholds (cleaned cv ≥ 10%, |drift| ≥ 5%, pass spread ≥ 5%, or raw " +
				'cv ≥ 10% under 30 samples a pass) — re-run before reading a ratio off them: ' +
				unstable.map((u) => `\`${u}\``).join(', '),
			''
		);
	}
	return lines.join('\n');
}

const markdown = render_markdown(report);
const json = JSON.stringify(report, null, '\t') + '\n';
const stamp = run_started.replace(/[:.]/g, '-').slice(0, 19);
const written: string[] = [];
const write = async (path: string, content: string): Promise<void> => {
	await writeFile(path, content);
	written.push(path);
};
await write(`${RESULTS_DIR}/${stamp}_${tsv_commit ?? 'nogit'}.${REPORT_TAG}.json`, json);
await write(`${RESULTS_DIR}/${stamp}_${tsv_commit ?? 'nogit'}.${REPORT_TAG}.md`, markdown);
if (save_report) {
	await write(`${RESULTS_DIR}/report.${REPORT_TAG}.json`, json);
	await write(`${RESULTS_DIR}/report.${REPORT_TAG}.md`, markdown);
}

console.log('\n' + markdown);
console.log(`Wrote ${written.join(', ')}`);
if (!save_report) {
	console.log(
		`(a limited run leaves results/report.${REPORT_TAG}.* alone; --save-report overwrites it)`
	);
}
