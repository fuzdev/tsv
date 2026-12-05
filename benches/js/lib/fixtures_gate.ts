/**
 * Shared engine for the per-language parse-conformance fixtures gates
 * (`diagnostics/svelte_fixtures_compare.ts`, `diagnostics/ts_fixtures_compare.ts`)
 * — the drop-in-parser analogs of test262 (JS) that run tsv against a canonical
 * parser's OWN adversarial test suite.
 *
 * Every such gate does the identical procedure — discover the canonical inputs
 * under a root, parse each with tsv + the canonical parser, bucket by verdict
 * asymmetry (parity / over-acceptance / over-rejection → sanctioned·known-gap·
 * unexpected), deep-diff the both-accept ASTs, and emit a stderr summary + JSON
 * report, exiting 1 on an `unexpected` over-rejection or a tsv crash. A crash
 * (`is_tsv_crash`: a native panic the corpus profile caught) is graded in no bucket, so it
 * can't read as parity or as a ledgered over-rejection; it is listed with its engine and
 * input in the comparison tools' FAIL block (`panic_report_lines`) after the report. Only the *config*
 * differs (root, input basenames, prune rule, language, sanction/known-gap
 * lists). Keeping the procedure here means a fix to the gate/report logic applies
 * to every language and the gates can't drift; each script stays a docstring +
 * config that explains its own oracle rationale.
 *
 * The AST-shape half reuses the SHARED diff engine `corpus_compare_parse.ts` grades with
 * (`parse_diff.ts`'s `diff_asts` + `parse_divergences.ts`'s `DOCUMENTED_MATCHERS`), so a
 * divergence cataloged there also shrinks the `corpus:compare:parse` count. It grades tsv's shipped wire — span-only, the one
 * every binding emits — against the oracle with its `loc` / `name_loc` stripped
 * (`lib/span_only.ts`), as `corpus:compare:parse`'s span-only arm does; `loc` itself is
 * that tool's loc arm's to grade. Verdict parity GATES; AST-shape is report-only.
 *
 * Runs under Node, from its gates' roots (`benches/js/roots/svelte_fixtures_compare.ts`,
 * `benches/js/roots/ts_fixtures_compare.ts`) and the `conformance.ts` driver, which bind its
 * deps (`FixturesGateDeps`): the suite checkout is read through read-only handles.
 *
 * @module
 */

import { basename, dirname, join } from 'node:path';

import type { CompareOutput, CompareReadDir, InitCompareImplementations } from './compare_cli.ts';
import {
	crash_text,
	is_tsv_crash,
	type PanicEntry,
	panic_report_lines
} from './divergence/panic_errors.ts';
import { first_line } from './error_text.ts';
import type { GatePins } from './gate_counts.ts';
import { sort_listing } from './listing_order.ts';
import { type DiffEntry, diff_asts, type MatchContext } from './parse_diff.ts';
import type { KnownGap, Sanction } from './parse_sanctions.ts';
import { span_only_replacer } from './span_only.ts';
import type { Language } from './types.ts';
import { type CanonicalVersions, load_all_versions } from './versions.ts';

/** What `run_fixtures_gate` reaches. */
export interface FixturesGateDeps {
	/** Loads the engines (`compare_engines.ts`), behind their freshness guard. */
	init_implementations: InitCompareImplementations;
	/**
	 * Opens a directory read-only, by a path as the gate spells it: relative to the checkout
	 * (`../svelte/packages/svelte/tests`, a positional root), or absolute. Throws when it
	 * can't.
	 */
	open_dir: (path: string) => Promise<CompareReadDir>;
	/** Where `--json` writes its report. */
	stdout: CompareOutput;
}

export interface FixturesGateConfig {
	/** Display title, e.g. `TypeScript-fixtures`. */
	title: string;
	/** The `Language` both parsers are invoked with. */
	language: Language;
	/** Suite root when no positional arg is given. */
	default_root: string;
	/** Canonical parse-INPUT basenames (excludes harness/output files). */
	input_basenames: Set<string>;
	/** Noun for the scanned-count line, e.g. `.ts inputs`. */
	input_noun: string;
	/** Directory names pruned wholesale during discovery. */
	prune_dir: (name: string) => boolean;
	/** Over-rejections tsv keeps deliberately (from `lib/parse_sanctions.ts`). */
	sanctioned: Sanction[];
	/** Parenthetical for the sanctioned report line, e.g. `tsv correctly stricter`. */
	sanctioned_note: string;
	/** Over-rejections tsv is wrong about — tracked, must only shrink. */
	known_gaps: KnownGap[];
	/** Canonical parser name for the FAIL message, e.g. `acorn-typescript`. */
	oracle_name: string;
	/**
	 * Oracle version-skew probe: the suite INPUTS come from a sibling checkout while
	 * the grading parser is the pinned npm oracle — the two can silently diverge.
	 * Compares the checkout's `package.json` version against the benches/js pin and
	 * warns on mismatch (non-fatal: a checkout tracking upstream main is legitimate,
	 * but the skew must be visible, not silent).
	 */
	oracle_pin?: { checkout_package_json: string; npm_package: keyof CanonicalVersions };
	/** Exact pinned counts (from `lib/gate_counts.ts`), enforced on full-suite runs only. */
	pins: GatePins;
}

interface OverRejection {
	path: string;
	error: string;
}

/** AST-diff groups keyed by signature, split documented vs undocumented. */
interface AstGroup {
	signature: string;
	documented: string | null;
	files: Set<string>;
	count: number;
	sample: { path: string; entry: DiffEntry } | null;
}

/**
 * The suite's inputs under `root`, depth first, each directory in `readdir`'s order
 * (`listing_order.ts`): `path` is `root` joined with the input's path beneath it. A directory
 * that can't be listed is reported and skipped, the root included.
 */
async function* discover(
	deps: FixturesGateDeps,
	root: string,
	config: FixturesGateConfig
): AsyncGenerator<{ path: string; content: string }> {
	let dir: CompareReadDir;
	try {
		dir = await deps.open_dir(root);
	} catch (e) {
		console.error(`Cannot read ${root}: ${e instanceof Error ? e.message : e}`);
		return;
	}
	yield* discover_beneath(dir, root, '', config);
}

async function* discover_beneath(
	dir: CompareReadDir,
	root: string,
	rel: string,
	config: FixturesGateConfig
): AsyncGenerator<{ path: string; content: string }> {
	const entries: Array<{ name: string; kind: string }> = [];
	try {
		for await (const entry of dir.list(rel)) entries.push(entry);
	} catch (e) {
		console.error(`Cannot read ${join(root, rel)}: ${e instanceof Error ? e.message : e}`);
		return;
	}
	for (const entry of sort_listing(entries)) {
		const entry_rel = rel === '' ? entry.name : `${rel}/${entry.name}`;
		if (entry.kind === 'directory') {
			if (!config.prune_dir(entry.name)) yield* discover_beneath(dir, root, entry_rel, config);
		} else if (config.input_basenames.has(entry.name)) {
			yield { path: join(root, entry_rel), content: await dir.read_text(entry_rel) };
		}
	}
}

/**
 * Run a per-language fixtures parse-conformance gate over `argv` (`--json`,
 * `--verbose`/`-v`, optional positional root override): scans the suite, prints a summary
 * to stderr (+ JSON to stdout under `--json`), and fails on a tsv crash, on any `unexpected`
 * over-rejection, and on a full-suite run on a stale ledger entry or a pinned count's move.
 * @returns the exit code
 */
export async function run_fixtures_gate(
	deps: FixturesGateDeps,
	config: FixturesGateConfig,
	argv: readonly string[]
): Promise<number> {
	const flags = new Set(argv.filter((a) => a.startsWith('-')));
	const json_mode = flags.has('--json');
	const verbose = flags.has('--verbose') || flags.has('-v');
	const root = argv.find((a) => !a.startsWith('-')) ?? config.default_root;

	const impls = await deps.init_implementations();
	if (impls === null) return 1;
	const { canonical, native } = impls;

	const buckets = {
		parity: 0,
		both_accept: 0,
		over_acceptance: [] as OverRejection[],
		sanctioned: [] as (OverRejection & { reason: string })[],
		known_gap: [] as (OverRejection & { category: string; reason: string })[],
		unexpected: [] as OverRejection[]
	};

	const ast_groups = new Map<string, AstGroup>();
	let ast_clean = 0;
	// Ledger-freshness tracking: which sanction / known-gap patterns actually
	// matched an over-rejection this run (see the stale check at the end).
	const used_sanctions = new Set<string>();
	const used_gaps = new Set<string>();

	function record_ast(path: string, diffs: DiffEntry[]): void {
		if (diffs.length === 0) {
			ast_clean++;
			return;
		}
		for (const entry of diffs) {
			const key = `${entry.signature}\0${entry.documented ?? ''}`;
			let g = ast_groups.get(key);
			if (!g) {
				g = {
					signature: entry.signature,
					documented: entry.documented,
					files: new Set(),
					count: 0,
					sample: null
				};
				ast_groups.set(key, g);
			}
			g.files.add(path);
			g.count++;
			if (!g.sample) g.sample = { path, entry };
		}
	}

	// tsv's crashes (`is_tsv_crash`), each with its engine and input: graded in no bucket, and
	// the run fails
	const panics: PanicEntry[] = [];

	let scanned = 0;
	for await (const file of discover(deps, root, config)) {
		scanned++;

		let tsv_ast: unknown;
		let tsv_err: string | null = null;
		try {
			tsv_ast = native.parse(file.content, config.language);
		} catch (e) {
			if (is_tsv_crash(e)) {
				panics.push({ label: `tsv: ${file.path}`, error: crash_text(e) });
				continue;
			}
			tsv_err = first_line(e);
		}

		let canon_ast: unknown;
		let canon_err: string | null = null;
		try {
			canon_ast = canonical.parse(file.content, config.language);
		} catch (e) {
			canon_err = first_line(e);
		}

		if (tsv_err && canon_err) {
			buckets.parity++;
		} else if (tsv_err && !canon_err) {
			// Over-rejection — classify sanctioned / known-gap / unexpected.
			const sanction = config.sanctioned.find((s) => file.path.includes(s.pattern));
			const gap = config.known_gaps.find((g) => file.path.includes(g.pattern));
			if (sanction) {
				used_sanctions.add(sanction.pattern);
				buckets.sanctioned.push({ path: file.path, error: tsv_err, reason: sanction.reason });
			} else if (gap) {
				used_gaps.add(gap.pattern);
				buckets.known_gap.push({
					path: file.path,
					error: tsv_err,
					category: gap.category,
					reason: gap.reason
				});
			} else {
				buckets.unexpected.push({ path: file.path, error: tsv_err });
			}
		} else if (!tsv_err && canon_err) {
			buckets.over_acceptance.push({ path: file.path, error: canon_err });
		} else {
			// Both accept — deep-diff the span-only ASTs (canonical serialized like the
			// sidecar, its `loc` / `name_loc` stripped).
			buckets.both_accept++;
			const canonical_root = JSON.parse(JSON.stringify(canon_ast, span_only_replacer));
			const ctx: MatchContext = {
				source: file.content,
				canonical_root,
				language: config.language,
				ours_form: 'npm'
			};
			const { diffs } = diff_asts(tsv_ast, canonical_root, ctx);
			record_ast(file.path, diffs);
		}
	}

	impls.dispose();

	// A run that graded nothing is a failure, not a pass — a missing suite
	// checkout (or a typo'd subtree path) exits 1. The tolerance point for
	// machines without the sibling checkouts is publish Step 3b's preflight
	// probe, which skips the whole aggregate with a warning BEFORE the gates
	// run; each gate itself is strict so a manual `npm run conformance`
	// can't green-skip a leg.
	if (scanned === 0) {
		if (json_mode) await deps.stdout.write(JSON.stringify({ root, scanned: 0 }, null, '\t') + '\n');
		console.error(
			`\n${config.title} parse-conformance gate — root: ${root}\n` +
				`FAIL: 0 ${config.input_noun} found — nothing was graded. ` +
				`Clone the suite checkout (expected at ${config.default_root}), or fix the path argument.`
		);
		return 1;
	}

	// Oracle version-skew probe (the scan above proved the checkout exists).
	if (config.oracle_pin) {
		const package_json = config.oracle_pin.checkout_package_json;
		try {
			const checkout_dir = await deps.open_dir(dirname(package_json));
			const checkout_pkg = JSON.parse(await checkout_dir.read_text(basename(package_json))) as {
				version?: string;
			};
			const pinned = (await load_all_versions()).canonical[config.oracle_pin.npm_package];
			if (checkout_pkg.version && checkout_pkg.version !== pinned) {
				console.error(
					`\n⚠ oracle version skew: ${config.oracle_pin.checkout_package_json} is v${checkout_pkg.version} but the ` +
						`${config.oracle_pin.npm_package} oracle is pinned v${pinned} — the suite INPUTS and the grading parser ` +
						`come from different versions. Align the checkout, or bump the canonical pins deliberately (see ` +
						`docs/benchmarks.md §"Canonical baseline is coupled").`
				);
			}
		} catch {
			// Checkout package.json unreadable — skew unknowable; not a gate concern.
		}
	}

	// --- Report -----------------------------------------------------------------

	const undocumented_groups = [...ast_groups.values()].filter((g) => g.documented === null);
	const documented_groups = [...ast_groups.values()].filter((g) => g.documented !== null);

	const gap_by_category = new Map<string, number>();
	for (const g of buckets.known_gap) {
		gap_by_category.set(g.category, (gap_by_category.get(g.category) ?? 0) + 1);
	}

	console.error(`\n${config.title} parse-conformance gate — root: ${root}`);
	console.error(`  scanned: ${scanned} ${config.input_noun}\n`);
	console.error(`  VERDICT`);
	console.error(`    parity (both reject):     ${buckets.parity}`);
	console.error(`    both accept:              ${buckets.both_accept}`);
	console.error(
		`    over-acceptance:          ${buckets.over_acceptance.length}  (deferred early-errors; findings not gated, COUNT pinned)`
	);
	console.error(
		`    over-rejection sanctioned:${buckets.sanctioned.length}  (${config.sanctioned_note})`
	);
	console.error(
		`    over-rejection known-gap: ${buckets.known_gap.length}  (tracked; ${
			[...gap_by_category.entries()].map(([c, n]) => `${c}=${n}`).join(', ') || 'none'
		})`
	);
	console.error(`    over-rejection UNEXPECTED: ${buckets.unexpected.length}  (new gap — GATES)`);
	console.error(`\n  AST-SHAPE (of the ${buckets.both_accept} both-accept)`);
	console.error(`    clean:                    ${ast_clean}`);
	console.error(`    documented diff groups:   ${documented_groups.length}`);
	console.error(
		`    undocumented diff groups: ${undocumented_groups.length}  (report-only — triage surface)`
	);

	for (const e of buckets.unexpected) {
		console.error(`\n    ✗ UNEXPECTED over-rejection: ${e.path}\n        ${e.error}`);
	}
	// AST-shape groups are a report-only triage surface — full detail only with -v
	// (or the --json report), so a green verdict run isn't buried under the groups.
	if (verbose) {
		for (const g of undocumented_groups) {
			console.error(
				`      · undocumented AST group: ${g.signature}  (${g.count} in ${g.files.size} file(s))` +
					(g.sample ? `  e.g. ${g.sample.path}` : '')
			);
		}
		for (const g of buckets.known_gap) console.error(`      · known-gap [${g.category}] ${g.path}`);
		for (const e of buckets.over_acceptance) console.error(`      · over-acceptance ${e.path}`);
	}

	const report = {
		root,
		scanned,
		verdict: {
			parity: buckets.parity,
			both_accept: buckets.both_accept,
			over_acceptance: buckets.over_acceptance,
			sanctioned: buckets.sanctioned,
			known_gap: buckets.known_gap,
			known_gap_by_category: Object.fromEntries(gap_by_category),
			unexpected: buckets.unexpected
		},
		ast: {
			both_accept: buckets.both_accept,
			clean: ast_clean,
			documented_groups: documented_groups.map((g) => ({
				signature: g.signature,
				matcher: g.documented,
				count: g.count,
				files: g.files.size
			})),
			undocumented_groups: undocumented_groups.map((g) => ({
				signature: g.signature,
				count: g.count,
				files: [...g.files].slice(0, 10),
				sample: g.sample ? { path: g.sample.path, entry: g.sample.entry } : null
			}))
		}
	};

	if (json_mode) await deps.stdout.write(JSON.stringify(report, null, '\t') + '\n');

	// After the report, in its stream (stderr; `--json`'s stdout stays one document), ahead of
	// every other verdict: a crashed file left the buckets, so the counts below can't be read
	if (panics.length > 0) {
		console.error('');
		for (const line of panic_report_lines(panics)) console.error(line);
		return 1;
	}

	if (undocumented_groups.length > 0) {
		console.error(
			`\nNOTE: ${undocumented_groups.length} undocumented AST-shape group(s) to triage (report-only, not ` +
				`gating) — catalog each into lib/parse_divergences.ts DOCUMENTED_MATCHERS (shared; also shrinks ` +
				`the corpus:compare:parse count) or fix as a writer/parser bug. Detail: -v or --json.`
		);
	}
	// Only the verdict half enforces: a NEW over-rejection in neither the sanction
	// list nor KNOWN_GAPS is a genuine drop-in regression.
	if (buckets.unexpected.length > 0) {
		console.error(
			`\nFAIL: ${buckets.unexpected.length} unexpected over-rejection(s) — tsv rejects input ${config.oracle_name} ` +
				`accepts, and it's neither sanctioned nor a tracked gap. Fix the parser, or — if tsv is correctly ` +
				`stricter — add a reasoned sanction entry; if it's a known gap, add a KNOWN_GAPS entry.`
		);
		return 1;
	}

	// Full-suite-only hygiene (a subtree run legitimately grades a slice):
	if (root === config.default_root) {
		// Ledger freshness: every sanction / known-gap entry must still match a live
		// over-rejection, mirroring scan_audit's ALLOW-list discipline. Otherwise a
		// fixed gap's entry rots dormant, an upstream fixture rename orphans it
		// silently, and a too-broad pattern can mask a NEW regression.
		const stale = [
			...config.sanctioned
				.filter((s) => !used_sanctions.has(s.pattern))
				.map((s) => `sanction: ${s.pattern}`),
			...config.known_gaps
				.filter((g) => !used_gaps.has(g.pattern))
				.map((g) => `known-gap: ${g.pattern}`)
		];
		if (stale.length > 0) {
			console.error(
				`\nFAIL: ${stale.length} stale ledger entr${stale.length === 1 ? 'y' : 'ies'} — matched no over-rejection in this full-suite run:\n` +
					stale.map((s) => `    · ${s}`).join('\n') +
					`\n  Delete the entry if its gap/leniency was fixed; update the pattern if upstream renamed the fixture.`
			);
			return 1;
		}

		// Pinned counts (exact — the suite checkout is version-gated by pins:audit
		// and the oracle is pinned, so these are deterministic): any move, up or
		// down, is a suite refresh or a behavior change and must be re-pinned
		// deliberately. Down = regression/gutted input; up = new inputs graded.
		const pin_failures = [
			scanned !== config.pins.scanned ? `scanned ${scanned} ≠ pinned ${config.pins.scanned}` : null,
			buckets.both_accept !== config.pins.both_accept
				? `both-accept ${buckets.both_accept} ≠ pinned ${config.pins.both_accept}`
				: null,
			// The one bucket the other two are blind to: a new over-acceptance comes out
			// of `parity`, moving neither of them. See `GatePins.over_acceptance`.
			buckets.over_acceptance.length !== config.pins.over_acceptance
				? `over-acceptance ${buckets.over_acceptance.length} ≠ pinned ${config.pins.over_acceptance}`
				: null
		].filter((f): f is string => f !== null);
		if (pin_failures.length > 0) {
			console.error(
				`\nFAIL: pinned count mismatch — ${pin_failures.join('; ')}. ` +
					`If this move is deliberate (suite refresh, behavior change), re-pin in lib/gate_counts.ts (see its update ritual).`
			);
			return 1;
		}
	}

	console.error(`\nOK: verdict parity holds (no unexpected over-rejections).`);
	return 0;
}
