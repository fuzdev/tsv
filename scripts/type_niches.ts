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
 * `target/type-niches/`. rustc names a crate's own types without the crate (`ast::Color`), and
 * cargo's JSON messages say which crate that is: its `compiler-artifact` message follows the
 * crate's lines. rustc prints only for the crates it compiles in that run, so each directory
 * is cleared first, and the build runs one job at a time so two crates' lines never
 * interleave. A language crate that printed nothing fails the sweep. Layout does not depend on
 * the optimization level or target features.
 *
 * The board names each enum `<crate>::<path>`, private ones included, by its path in the crate
 * that declares it. One that only a dependent lays out (an instantiation of a generic, say) is
 * named as that dependent prints it, with the dependent after it: `tsv_lang::Foo<…> (in tsv_ts)`.
 *
 * ## Blind spots
 *
 * The test is a heuristic over rustc's printout: at least three variants, one of them carrying
 * a payload, and no `discriminant` line. Two variants are left out, as telling them apart is
 * one comparison under either encoding. A type no crate lays out is not printed: one behind a
 * feature that is off (only `tsv_svelte`'s default features are built), or one nothing uses. A
 * crate's top-level module that shares a name with a dependency or a std crate reads as foreign.
 * An instantiation only a dependent lays out gets no row of its own on a target where an enum of
 * the same name and layout already has one, so its row from the other target shows `-` there. Two
 * enums a crate prints by one path (locals of two blocks in one function) are read as the last.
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

/** Each compiled crate's printed types, by the crate's name. */
export type CrateTypes = ReadonlyMap<string, ReadonlyMap<string, TypeLayout>>;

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

/** The crates whose enums are swept. */
export const LANGUAGE_CRATES: ReadonlyArray<string> = [
	'tsv_lang',
	'tsv_html',
	'tsv_ts',
	'tsv_css',
	'tsv_svelte'
];

/** The crates of std that rustc's type names start with, which cargo does not build. */
const STD_CRATES: ReadonlyArray<string> = ['std', 'core', 'alloc', 'hashbrown', 'unwind'];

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

/**
 * Splits a `--message-format json-render-diagnostics` build's stdout into each crate's types: the
 * lines ahead of a crate's `compiler-artifact` message are that crate's.
 */
export const parse_crate_types = (stdout: string): Map<string, Map<string, TypeLayout>> => {
	const crates = new Map<string, Map<string, TypeLayout>>();
	let printed: Array<string> = [];
	for (const line of stdout.split('\n')) {
		if (!line.startsWith('{')) {
			printed.push(line);
			continue;
		}
		const message = JSON.parse(line) as { reason: string; target?: { name: string } };
		if (message.reason !== 'compiler-artifact') continue;
		crates.set(message.target!.name, parse_type_sizes(printed.join('\n')));
		printed = [];
	}
	return crates;
};

/** The language crates with no printed type, whose enums a board would silently lack. */
export const unprinted_crates = (crates: CrateTypes): Array<string> =>
	LANGUAGE_CRATES.filter((name) => !crates.get(name)?.size);

/** Whether `layout` is an enum of at least three variants, one with a payload, and no tag of its own. */
export const is_niche_tagged = (layout: TypeLayout): boolean =>
	layout.variants.length >= 3 &&
	layout.discriminant === null &&
	layout.variants.some((v) => v.size > 0);

/** The first segment of a type's path. */
const path_head = (name: string): string => name.slice(0, Math.max(0, name.indexOf('::')));

/** What a type keeps under every path it is printed by: its own name, without arguments, and its layout. */
const layout_key = (layout: TypeLayout): string => {
	let path = layout.name.replaceAll('->', '');
	// innermost first, as an enum local to a method is printed `a::<impl a::X>::f::Step`
	while (/<[^<>]*>/.test(path)) path = path.replace(/<[^<>]*>/g, '');
	return JSON.stringify([path.split('::').at(-1), { ...layout, name: '' }]);
};

/** One target's enums of the language crates, by their names on the board (module doc). */
const language_enums = (crates: CrateTypes): Map<string, TypeLayout> => {
	const foreign = new Set([...STD_CRATES, ...crates.keys()]);
	const enums = new Map<string, TypeLayout>();
	const keys = new Set<string>();
	const from_dependents: Array<[name: string, layout: TypeLayout]> = [];
	for (const crate of LANGUAGE_CRATES) {
		for (const layout of crates.get(crate)?.values() ?? []) {
			if (layout.variants.length === 0) continue;
			const head = path_head(layout.name);
			if (!foreign.has(head)) {
				enums.set(`${crate}::${layout.name}`, layout);
				keys.add(layout_key(layout));
			} else if (LANGUAGE_CRATES.includes(head)) {
				from_dependents.push([`${layout.name} (in ${crate})`, layout]);
			}
		}
	}
	// a dependent can print a type by a path re-exported from another crate, so its own is found by key
	for (const [name, layout] of from_dependents) {
		const key = layout_key(layout);
		if (keys.has(key)) continue;
		keys.add(key);
		enums.set(name, layout);
	}
	return enums;
};

/** The language crates' enums that are niche-tagged on either target, by name. */
export const niche_rows = (host: CrateTypes, wasm32: CrateTypes): Array<NicheRow> => {
	const host_enums = language_enums(host);
	const wasm32_enums = language_enums(wasm32);
	const rows: Array<NicheRow> = [];
	for (const name of [...new Set([...host_enums.keys(), ...wasm32_enums.keys()])].sort()) {
		const h = host_enums.get(name) ?? null;
		const w = wasm32_enums.get(name) ?? null;
		if ((h && is_niche_tagged(h)) || (w && is_niche_tagged(w))) {
			rows.push({ name, host: h, wasm32: w });
		}
	}
	return rows;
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
 * @returns the exit code: `1` when a build fails or a language crate printed no types, else `0`
 */
export const run_type_niches = async (deps: TypeNichesDeps): Promise<number> => {
	const boards = new Map<string, CrateTypes>();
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
				'1',
				'--message-format',
				'json-render-diagnostics'
			],
			{ cwd: deps.checkout, max_bytes: 512 * 1024 * 1024 }
		);
		if (result.kind !== 'exited' || result.code !== 0 || result.truncated) {
			console.error(result.stderr.trimEnd());
			console.error(`✗ the ${target.key} build failed`);
			return 1;
		}
		const crates = parse_crate_types(result.stdout);
		const unprinted = unprinted_crates(crates);
		if (unprinted.length > 0) {
			console.error(`✗ the ${target.key} build printed no types for ${unprinted.join(', ')}`);
			return 1;
		}
		boards.set(target.key, crates);
	}
	const rows = niche_rows(boards.get('host')!, boards.get('wasm32')!);
	console.log(format_niche_board(rows));
	console.log(`${rows.length} niche-tagged enums`);
	return 0;
};
