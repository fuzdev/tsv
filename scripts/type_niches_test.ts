/**
 * `type_niches`: the `-Zprint-type-sizes` reader, the split into crates, the niche-tag test and
 * the names and rows of the board. No test runs cargo.
 */

import { deepStrictEqual, match, strictEqual } from 'node:assert';
import type { FsDir, FsReadDir } from '@fuzdev/gro/fs.ts';
import type { SpawnProgram } from '@fuzdev/gro/spawn.ts';
import { afterEach, test, vi } from 'vitest';

import {
	is_niche_tagged,
	LANGUAGE_CRATES,
	niche_rows,
	parse_crate_types,
	parse_type_sizes,
	run_type_niches,
	type TypeLayout,
	unprinted_crates
} from './type_niches.ts';

/** An enum as rustc prints it: `tag` is its discriminant's width, or `null` for a niche. */
const printed = (
	name: string,
	size: number,
	tag: number | null,
	variants: Record<string, number>
): string =>
	[
		`print-type-size type: \`${name}\`: ${size} bytes, alignment: 4 bytes`,
		...(tag === null ? [] : [`print-type-size     discriminant: ${tag} bytes`]),
		...Object.entries(variants).flatMap(([variant, width]) => [
			`print-type-size     variant \`${variant}\`: ${width} bytes`,
			`print-type-size         field \`.0\`: ${width} bytes`
		])
	].join('\n');

/** A build's stdout: each crate's printed types, then its `compiler-artifact` message. */
const build_stdout = (...crates: Array<[crate: string, ...types: Array<string>]>): string =>
	[
		...crates.flatMap(([crate, ...types]) => [
			...types,
			JSON.stringify({ reason: 'build-script-executed', package_id: crate }),
			JSON.stringify({ reason: 'compiler-artifact', target: { name: crate } })
		]),
		JSON.stringify({ reason: 'build-finished', success: true }),
		''
	].join('\n');

const row_names = (...crates: Array<[crate: string, ...types: Array<string>]>): Array<string> =>
	niche_rows(parse_crate_types(build_stdout(...crates)), new Map()).map((r) => r.name);

const THREE = { A: 12, B: 8, C: 0 };

afterEach(() => {
	vi.restoreAllMocks();
});

test('reads each type, its discriminant and variants', () => {
	const types = parse_type_sizes(
		[
			printed('ast::TSType', 24, 4, { A: 20, B: 20, C: 4 }),
			printed('ast::Color', 52, null, { Rgb: 52, Hsl: 40, Named: 0 })
		].join('\n')
	);
	deepStrictEqual(types.get('ast::TSType'), {
		name: 'ast::TSType',
		size: 24,
		discriminant: 4,
		variants: [
			{ name: 'A', size: 20 },
			{ name: 'B', size: 20 },
			{ name: 'C', size: 4 }
		]
	});
	strictEqual(types.get('ast::Color')!.discriminant, null);
});

test('a niche needs three variants, one with a payload, and no discriminant', () => {
	const layout = (discriminant: number | null, ...sizes: Array<number>): TypeLayout => ({
		name: 'T',
		size: 8,
		discriminant,
		variants: sizes.map((size, i) => ({ name: `V${i}`, size }))
	});
	strictEqual(is_niche_tagged(layout(null, 8, 4, 0)), true);
	strictEqual(is_niche_tagged(layout(null, 1, 0, 0)), true);
	strictEqual(is_niche_tagged(layout(1, 8, 4, 0)), false);
	strictEqual(is_niche_tagged(layout(null, 8, 4)), false);
	strictEqual(is_niche_tagged(layout(null, 0, 0, 0)), false);
});

test('an enum of any module is named by the crate that printed it', () => {
	deepStrictEqual(
		row_names(
			['tsv_ts', printed('printer::needs_parens::ParenContext', 2, null, THREE)],
			['tsv_css', printed('ast::Color', 52, null, THREE), printed('Root', 12, null, THREE)],
			['tsv_svelte', printed('ast::Color', 52, null, THREE)]
		),
		[
			'tsv_css::Root',
			'tsv_css::ast::Color',
			'tsv_svelte::ast::Color',
			'tsv_ts::printer::needs_parens::ParenContext'
		]
	);
});

test("a dependency's and std's enums are dropped, in their own crate and in a language crate", () => {
	const grapheme = printed('unicode_segmentation::grapheme::GraphemeState', 12, null, THREE);
	deepStrictEqual(
		row_names(
			['unicode_segmentation', printed('grapheme::GraphemeState', 12, null, THREE)],
			['tsv_lang', grapheme, printed('std::borrow::Three<str>', 12, null, THREE)],
			['tsv_cli', printed('cli::Command', 12, null, THREE)]
		),
		[]
	);
});

test('an enum its dependents print again, by a re-exported path, is listed once', () => {
	deepStrictEqual(
		row_names(
			['tsv_lang', printed('error::Repr', 96, null, THREE)],
			['tsv_ts', printed('ast::options::Value<Rule>', 12, null, THREE)],
			[
				'tsv_svelte',
				printed('tsv_ts::ast::Value<tsv_ts::Rule>', 12, null, THREE),
				printed('tsv_ts::Repr', 96, null, THREE)
			]
		),
		['tsv_lang::error::Repr', 'tsv_ts::ast::options::Value<Rule>']
	);
});

test('an enum only a dependent lays out is listed once, with the dependent', () => {
	const slot = printed('tsv_lang::store::Slot<tsv_css::ast::Rule>', 12, null, THREE);
	deepStrictEqual(
		row_names(
			['tsv_lang', printed('store::Slot<u8>', 4, 1, { A: 1, B: 1, C: 0 })],
			['tsv_css', printed('tsv_lang::store::Slot<ast::Rule>', 12, null, THREE)],
			['tsv_svelte', slot]
		),
		['tsv_lang::store::Slot<ast::Rule> (in tsv_css)']
	);
});

test('a dependent copy is matched by its own name: at the crate root, inside a method, over a fn pointer', () => {
	deepStrictEqual(
		row_names(
			[
				'tsv_lang',
				printed('Root', 12, null, THREE),
				printed('a::<impl a::X<u8>>::f::Step', 16, null, THREE),
				printed('a::Call<fn(u8) -> a::X>', 20, null, THREE)
			],
			[
				'tsv_ts',
				printed('tsv_lang::Root', 12, null, THREE),
				printed('tsv_lang::Call<fn(u8) -> tsv_lang::X>', 20, null, THREE),
				printed('tsv_lang::Pick<fn(u8) -> tsv_lang::X>', 20, null, THREE),
				printed('tsv_lang::a::<impl tsv_lang::X<u8>>::f::Step', 16, null, THREE),
				printed('tsv_lang::a::<impl tsv_lang::X<u8>>::f::Other', 16, null, THREE)
			]
		),
		[
			'tsv_lang::Pick<fn(u8) -> tsv_lang::X> (in tsv_ts)',
			'tsv_lang::Root',
			'tsv_lang::a::<impl a::X<u8>>::f::Step',
			'tsv_lang::a::<impl tsv_lang::X<u8>>::f::Other (in tsv_ts)',
			'tsv_lang::a::Call<fn(u8) -> a::X>'
		]
	);
});

test('a row holds both targets, and either being niched lists it', () => {
	const types = (tag: number | null, extra: Array<string> = []) =>
		parse_crate_types(build_stdout(['tsv_ts', printed('a::E', 16, tag, THREE), ...extra]));
	const rows = niche_rows(types(4), types(null, [printed('a::Wasm', 12, null, THREE)]));
	deepStrictEqual(
		rows.map((r) => [r.name, r.host?.discriminant, r.wasm32?.discriminant]),
		[
			['tsv_ts::a::E', 4, null],
			['tsv_ts::a::Wasm', undefined, null]
		]
	);
});

/** Runs the sweep over a fake cargo that prints `stdout` for each target. */
const run_over = async (
	stdout: string,
	ended: { code?: number; truncated?: boolean } = {}
): Promise<{ code: number; out: string; err: string; calls: Array<string> }> => {
	const calls: Array<string> = [];
	const out: Array<string> = [];
	const err: Array<string> = [];
	vi.spyOn(console, 'log').mockImplementation((line) => void out.push(line));
	vi.spyOn(console, 'error').mockImplementation((line) => void err.push(line));
	const code = await run_type_niches({
		checkout: {} as FsReadDir,
		target: {
			path: '/checkout/target',
			remove: async (path: string) => void calls.push(`remove ${path}`)
		} as unknown as FsDir,
		cargo: {
			out: async (args: Array<string>) => {
				calls.push(args.join(' '));
				return { kind: 'exited', code: 0, stdout, stderr: '', truncated: false, ...ended };
			}
		} as unknown as SpawnProgram
	});
	return { code, out: out.join('\n'), err: err.join('\n'), calls };
};

test('a language crate that printed no types fails the sweep, naming it', async () => {
	const all = LANGUAGE_CRATES.map((crate): [string, string] => [
		crate,
		printed('a::E', 12, null, THREE)
	]);
	const full = await run_over(build_stdout(...all));
	strictEqual(full.code, 0);
	match(full.out, /^5 niche-tagged enums$/m);

	const silent = all.map(([crate, types]): [string, ...Array<string>] =>
		crate === 'tsv_css' ? [crate] : [crate, types]
	);
	const missing = all.filter(([crate]) => crate !== 'tsv_css');
	for (const crates of [silent, missing]) {
		const stdout = build_stdout(...crates);
		deepStrictEqual(unprinted_crates(parse_crate_types(stdout)), ['tsv_css']);
		const result = await run_over(stdout);
		strictEqual(result.code, 1);
		match(result.err, /the host build printed no types for tsv_css$/m);
		strictEqual(result.out, '');
	}
});

test('each target is cleared, then built one job at a time with JSON messages', async () => {
	const { calls } = await run_over(
		build_stdout(
			...LANGUAGE_CRATES.map((crate): [string, string] => [crate, printed('a::E', 12, null, THREE)])
		)
	);
	const build = (args: string, key: string): string =>
		`build -p tsv_svelte ${args}--target-dir /checkout/target/type-niches/${key} --jobs 1 ` +
		'--message-format json-render-diagnostics';
	deepStrictEqual(calls, [
		'remove type-niches/host',
		build('', 'host'),
		'remove type-niches/wasm32',
		build('--target wasm32-unknown-unknown ', 'wasm32')
	]);
});

test('a failed or truncated build fails the sweep', async () => {
	for (const ended of [{ code: 101 }, { truncated: true }]) {
		const result = await run_over('', ended);
		strictEqual(result.code, 1);
		match(result.err, /the host build failed$/m);
	}
});
