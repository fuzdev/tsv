/**
 * The niche sweep: lists every enum in the language crates whose tag rustc encodes in a
 * niche of one variant's payload rather than in a discriminant of its own, on the host and on
 * wasm32.
 *
 * ## Why
 *
 * A niche-encoded tag is free in size and paid at every `match`, which decodes the tag from the
 * payload before it can dispatch. Narrowing a row can hand an enum that holds it such a niche
 * at an unchanged size, so no size assert sees it. The store checklist (`docs/architecture.md`
 * §Changing an AST shape: the checklist) runs this before and after a layout edit and diffs the
 * two boards. An enum that must keep its tag explicit says so in its doc comment and is pinned
 * there.
 *
 * ## How
 *
 * Two dev builds of `tsv_svelte` (which links every language crate) with
 * `-Zprint-type-sizes`, one per target, each into its own directory under
 * `target/type-niches/`. rustc prints the sizes only for the crates it compiles in that run, so
 * each directory is cleared first, and the build runs one job at a time so two crates' lines
 * never interleave. Layout does not depend on the optimization level or target features.
 *
 * ## Blind spots
 *
 * The test is a heuristic over rustc's printout: at least three variants, at least two carrying
 * a payload, and no `discriminant` line. Only types whose printed name starts with `tsv_` or
 * `ast::` are read; rustc prints a crate's own types crate-relative and again by full path from
 * its dependents (re-exported, so the module path can differ), so a crate-relative row whose
 * type name and variants match a full-path row is dropped. Only `tsv_svelte`'s default
 * features are built.
 *
 * ## Reach
 *
 * `cargo` (with `RUSTC_BOOTSTRAP=1` for the `-Z` flag) in the checkout, and the checkout's
 * `target/` for the two build directories (`TypeNichesDeps`, built by
 * `scripts/roots/type_niches.ts`).
 *
 * @module
 */

import type { FsDir, FsReadDir } from '@fuzdev/gro/fs.ts';
import type { SpawnProgram } from '@fuzdev/gro/spawn.ts';

/** One type's layout as `-Zprint-type-sizes` prints it. */
export interface TypeLayout {
	name: string;
	size: number;
	/** The discriminant's width in bytes, or `null` when no discriminant line is printed. */
	discriminant: number | null;
	variants: Array<{ name: string; size: number }>;
}

/** One niche-tagged enum, its layout on each target (`null` where that target lacks the type). */
export interface NicheRow {
	name: string;
	host: TypeLayout | null;
	wasm32: TypeLayout | null;
}

/** The targets swept, each with the `cargo build` arguments that select it. */
export const NICHE_TARGETS = [
	{ key: 'host', args: [] },
	{ key: 'wasm32', args: ['--target', 'wasm32-unknown-unknown'] }
] as const;

/** What a niche sweep's `cargo` child must be given, fixed when its handle is made. */
export const TYPE_NICHES_CARGO_ENV: Readonly<Record<string, string>> = {
	RUSTC_BOOTSTRAP: '1',
	RUSTFLAGS: '-Zprint-type-sizes',
	CARGO_INCREMENTAL: '0'
};

/** The build directories' parent, beneath the checkout's `target/`. */
export const TYPE_NICHES_DIR = 'type-niches';

/** Parses `-Zprint-type-sizes` output into a layout per type name. */
export const parse_type_sizes = (text: string): Map<string, TypeLayout> => {
	const types = new Map<string, TypeLayout>();
	let current: TypeLayout | null = null;
	for (const line of text.split('\n')) {
		const type = /^print-type-size type: `(.*)`: (\d+) bytes, alignment: \d+ bytes/.exec(line);
		if (type) {
			current = { name: type[1]!, size: Number(type[2]), discriminant: null, variants: [] };
			types.set(current.name, current);
			continue;
		}
		if (current === null) continue;
		const discriminant = /^print-type-size\s+discriminant: (\d+) bytes/.exec(line);
		if (discriminant) {
			current.discriminant = Number(discriminant[1]);
			continue;
		}
		const variant = /^print-type-size\s+variant `(.*)`: (\d+) bytes/.exec(line);
		if (variant) current.variants.push({ name: variant[1]!, size: Number(variant[2]) });
	}
	return types;
};

/** Whether `layout` is an enum of at least three variants, two with a payload, and no tag of its own. */
export const is_niche_tagged = (layout: TypeLayout): boolean =>
	layout.variants.length >= 3 &&
	layout.discriminant === null &&
	layout.variants.filter((v) => v.size > 0).length >= 2;

const is_swept_name = (name: string): boolean =>
	name.startsWith('tsv_') || name.startsWith('ast::');

/** A type's last path segment and its variants' names, which a re-exported path keeps. */
const layout_key = (layout: TypeLayout): string =>
	`${layout.name.slice(layout.name.lastIndexOf('::') + 2)}|${layout.variants.map((v) => v.name).join(',')}`;

/** The niche-tagged enums on either target, by name, crate-relative duplicates dropped. */
export const niche_rows = (
	host: Map<string, TypeLayout>,
	wasm32: Map<string, TypeLayout>
): Array<NicheRow> => {
	const rows: Array<NicheRow> = [];
	for (const name of [...new Set([...host.keys(), ...wasm32.keys()])].sort()) {
		if (!is_swept_name(name)) continue;
		const h = host.get(name) ?? null;
		const w = wasm32.get(name) ?? null;
		if ((h && is_niche_tagged(h)) || (w && is_niche_tagged(w))) {
			rows.push({ name, host: h, wasm32: w });
		}
	}
	const full = new Set(
		rows.filter((r) => r.name.startsWith('tsv_')).map((r) => layout_key((r.host ?? r.wasm32)!))
	);
	return rows.filter(
		(r) => r.name.startsWith('tsv_') || !full.has(layout_key((r.host ?? r.wasm32)!))
	);
};

const encoding = (layout: TypeLayout | null): string =>
	layout === null ? '-' : layout.discriminant === null ? 'niche' : `tag${layout.discriminant}`;

/** The board: one line per row, the size and tag encoding on each target and the widest variant. */
export const format_niche_board = (rows: ReadonlyArray<NicheRow>): string => {
	const width = Math.max(4, ...rows.map((r) => r.name.length));
	const lines = [
		`${'type'.padEnd(width)}  host   enc  wasm32   enc  variants  widest`,
		...rows.map((r) => {
			const layout = (r.host ?? r.wasm32)!;
			const widest = layout.variants.reduce((a, b) => (b.size > a.size ? b : a));
			return (
				`${r.name.padEnd(width)}  ${String(r.host?.size ?? '-').padStart(4)} ` +
				`${encoding(r.host).padStart(5)}  ${String(r.wasm32?.size ?? '-').padStart(6)} ` +
				`${encoding(r.wasm32).padStart(5)}  ${String(layout.variants.length).padStart(8)}  ` +
				`${widest.name}=${widest.size}`
			);
		})
	];
	return lines.join('\n');
};

/** What `run_type_niches` reaches. */
export interface TypeNichesDeps {
	/** The checkout, cargo's working directory. */
	checkout: FsReadDir;
	/** The checkout's `target/`, beneath which the build directories are cleared and made. */
	target: FsDir;
	/** `cargo`, given `TYPE_NICHES_CARGO_ENV`. */
	cargo: SpawnProgram;
}

/**
 * The sweep (module doc), printing the board to stdout.
 * @returns the exit code: `1` when a build fails, else `0`
 */
export const run_type_niches = async (deps: TypeNichesDeps): Promise<number> => {
	const boards = new Map<string, Map<string, TypeLayout>>();
	for (const target of NICHE_TARGETS) {
		const dir = `${TYPE_NICHES_DIR}/${target.key}`;
		await deps.target.remove(dir, { recursive: true, missing_ok: true });
		console.error(`building tsv_svelte (${target.key}) with -Zprint-type-sizes`);
		const result = await deps.cargo.out(
			[
				'build',
				'-p',
				'tsv_svelte',
				...target.args,
				'--target-dir',
				`${deps.target.path}/${dir}`,
				'--jobs',
				'1'
			],
			{ cwd: deps.checkout, max_bytes: 512 * 1024 * 1024 }
		);
		if (result.kind !== 'exited' || result.code !== 0 || result.truncated) {
			console.error(result.stderr.trimEnd());
			console.error(`✗ the ${target.key} build failed`);
			return 1;
		}
		boards.set(target.key, parse_type_sizes(result.stdout));
	}
	const rows = niche_rows(boards.get('host')!, boards.get('wasm32')!);
	console.log(format_niche_board(rows));
	console.log(`${rows.length} niche-tagged enums`);
	return 0;
};
