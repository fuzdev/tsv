/**
 * The conformance report's REJECT sets: inputs a correct parser must refuse, graded per row by
 * the pre-flight's reject pass (`bench_preflight.ts`) into `rejection_by_source`.
 *
 * They are loaded here and never through `CorpusLoader`, so no reject can reach the coverage
 * surface: coverage counts accepts, and a must-reject file there would score every parser that
 * rightly refuses it as failing.
 *
 * Two sets, both TypeScript-group inputs and both harvested by tool-neutral metadata:
 *
 * - **test262's parse negatives** (`harvest_test262.ts`): the tests whose front matter names a
 *   `negative:` parse phase. test262 does not tell a grammar error from an early error (a static
 *   semantic rule, like a duplicate `__proto__` or `let` as a lexical name), so the set holds
 *   both, and a parser that defers early errors — tsv by design — refuses only part of it. The
 *   report labels the set so (`early_errors: true`). The same tsv-scope filter as the positives
 *   applies (`test262 --emit-manifest` drops Annex B and the other out-of-scope tests first).
 * - **the tsc-corpus rejects** (`harvest_ts_repo.ts`): the TypeScript test cases tsc's own PARSER
 *   refuses, so grammar errors alone — the checker's refusals are left out on purpose. tsc is the
 *   judge here, so its row reads 100% by construction.
 *
 * @module
 */

import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';

import { detect_language } from './corpus.ts';
import { TEST262_NEGATIVES_PIN, TS_REPO_REJECTS_PIN } from './gate_counts.ts';
import { is_js_path, type ParseGoal, type SourceFile } from './types.ts';

/** One reject set: where its harvest writes it, and what the report says about it. */
export interface RejectSet {
	/** The harvested list, project-root-relative — also the report's source key. */
	source: string;
	/** Its exact size (`lib/gate_counts.ts`); a list of another size is refused. */
	pin: number;
	/** The task that writes it, named in a refusal. */
	task: string;
	/**
	 * Whether the set mixes early errors in with grammar errors, so a parser that defers static
	 * semantics refuses only part of it by design.
	 */
	early_errors: boolean;
	/** The row that chose the set, whose cell is 100% by construction; `null` for none. */
	judge: string | null;
}

/** The reject sets, in report order. */
export const REJECT_SETS: ReadonlyArray<RejectSet> = [
	{
		source: 'benches/js/.cache/test262_negatives.json',
		pin: TEST262_NEGATIVES_PIN,
		task: 'bench:harvest:test262',
		early_errors: true,
		judge: null
	},
	{
		source: 'benches/js/.cache/ts_repo_rejects.json',
		pin: TS_REPO_REJECTS_PIN,
		task: 'bench:harvest:ts-repo',
		early_errors: false,
		judge: 'tsc'
	}
];

/** What a strict-only test262 negative is parsed behind: the harness's own prefix. */
export const STRICT_PREFIX = '"use strict";\n';

/** One list entry, as either harvest writes it. */
type RejectEntry = string | { path: string; goal?: ParseGoal; strict_prefix?: boolean };

/**
 * Read one reject set as the sources a row parses, sorted by path, or `null` when its list is
 * absent. A strict-only entry's content carries `STRICT_PREFIX`, so every row reads the source
 * test262 grades; its `bytes` count the prefix too, being what the row parsed.
 */
export async function load_reject_set(set: RejectSet): Promise<SourceFile[] | null> {
	let raw: RejectEntry[];
	try {
		raw = JSON.parse(await readFile(resolve(set.source), 'utf8')) as RejectEntry[];
	} catch (e) {
		if ((e as NodeJS.ErrnoException).code === 'ENOENT') return null;
		throw e;
	}
	const entries = raw.map((e) => (typeof e === 'string' ? { path: e } : e));
	entries.sort((a, b) => a.path.localeCompare(b.path));
	const files: SourceFile[] = [];
	for (const entry of entries) {
		const path = resolve(entry.path);
		const language = detect_language(path);
		if (language !== 'typescript') {
			throw new Error(`${set.source}: ${entry.path} is not a TypeScript-family file`);
		}
		let source: string;
		try {
			source = await readFile(path, 'utf8');
		} catch (e) {
			throw new Error(
				`${set.source} lists ${entry.path}, which can't be read — is its checkout present? ` +
					`(re-run \`npm run ${set.task}\` after restoring it): ${(e as Error).message}`
			);
		}
		const content = entry.strict_prefix === true ? STRICT_PREFIX + source : source;
		files.push({
			path,
			content,
			language,
			bytes: Buffer.byteLength(content, 'utf8'),
			source: set.source,
			goal: entry.goal,
			...(is_js_path(path) ? { js: true } : {})
		});
	}
	return files;
}
