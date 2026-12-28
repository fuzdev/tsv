import { deepStrictEqual, ok, strictEqual, throws } from 'node:assert';
import { test } from 'vitest';

import {
	COLLECTION_EXCESS_ERRORS,
	COLLECTION_FLOOR_US,
	collection_lines,
	type CollectionReading,
	collection_rows,
	type CollectionRow,
	type CollectionWalls,
	read_collections,
	with_instructions
} from './perf_ab_collections.ts';
import { ab_row, WALL_REGRESSION_PCT } from './perf_ab_verdict.ts';

/** Per-round noise, in percent, that no two collections or sides share: a fixed sequence, so a
 * run of these tests reads the same rounds every time. */
const noise = (seed: number): (() => number) => {
	let state = seed;
	return () => {
		state = (state * 1103515245 + 12345) % 2147483648;
		return (state / 2147483648) * 2 - 1;
	};
};

interface Synthetic {
	/** The base wall, in µs. */
	us: number;
	/** The candidate's true change, in percent. */
	pct?: number;
	/** The widest noise a sample takes, in percent. */
	noise_pct?: number;
}

const ROUNDS = 6;

/** The rows of a language made of `parts`, and the paired delta of its total, as the graded row
 * reads it. */
const synthesize = (
	parts: Record<string, Synthetic>,
	seed = 1
): { rows: Record<string, CollectionRow>; total_pct: number; all: Array<CollectionRow> } => {
	const next = noise(seed);
	const base = Array.from({ length: ROUNDS }, () => 0);
	const cand = Array.from({ length: ROUNDS }, () => 0);
	const collections = Object.entries(parts).map(([name, part]): CollectionWalls => {
		const sample = (us: number): number => us * (1 + (next() * (part.noise_pct ?? 0.5)) / 100);
		const walls = {
			base: base.map(() => sample(part.us)),
			cand: cand.map(() => sample(part.us * (1 + (part.pct ?? 0) / 100)))
		};
		for (let r = 0; r < ROUNDS; r++) {
			base[r]! += walls.base[r]!;
			cand[r]! += walls.cand[r]!;
		}
		return { name, files: 1, bytes: 1, ...walls };
	});
	const all = collection_rows('svelte', 'format', { base, cand }, collections);
	return {
		all,
		rows: Object.fromEntries(all.map((row) => [row.collection, row])),
		total_pct: ab_row(
			'svelte',
			'format',
			{ wall_us: base, instructions: [] },
			{ wall_us: cand, instructions: [] }
		).wall_pct
	};
};

const readings = (rows: ReadonlyArray<CollectionRow>): Array<CollectionReading> =>
	rows.map((row) => row.reading);

test('a slow collection inside a passing total is picked, and nothing beside it', () => {
	for (let seed = 1; seed <= 50; seed++) {
		const { rows, all, total_pct } = synthesize(
			{
				big: { us: 40_000 },
				mid: { us: 30_000 },
				small: { us: 18_000 },
				slow: { us: 12_000, pct: 5 }
			},
			seed
		);
		ok(total_pct < WALL_REGRESSION_PCT, `the total passes: ${total_pct}`);
		strictEqual(rows.slow!.reading, 'warn');
		deepStrictEqual(readings(all), ['even', 'even', 'even', 'warn']);
		ok(Math.abs(rows.slow!.share_pct - 12) < 0.5);
	}
});

test('a shift every collection shares picks none, however large', () => {
	for (const pct of [-10, -2, 0, 2, 10]) {
		for (let seed = 1; seed <= 50; seed++) {
			const { all } = synthesize(
				{ a: { us: 40_000, pct }, b: { us: 30_000, pct }, c: { us: 5_000, pct } },
				seed
			);
			deepStrictEqual(readings(all), ['even', 'even', 'even']);
		}
	}
});

test('a noisy collection under the floor is shown and never picked', () => {
	let wide = 0;
	for (let seed = 1; seed <= 200; seed++) {
		const { rows, all } = synthesize(
			{ a: { us: 40_000 }, b: { us: 30_000 }, tiny: { us: 200, noise_pct: 20 } },
			seed
		);
		if (rows.tiny!.excess_pct! > 3) wide++;
		deepStrictEqual(readings(all), ['even', 'even', 'small']);
	}
	// the noise does read as an excess: it is the floor that keeps it out
	ok(wide > 0);
	// and a true slowdown there is shown but not picked either
	const { rows } = synthesize({ a: { us: 40_000 }, b: { us: 900, pct: 30 } });
	ok(rows.b!.wall_pct! > 25);
	strictEqual(rows.b!.reading, 'small');
	ok(rows.b!.base_wall_us < COLLECTION_FLOOR_US);
});

test('an excess inside its own error is not picked', () => {
	const total = {
		base: Array(6).fill(100_000),
		cand: [100_000, 101_800, 100_100, 101_900, 100_000, 101_700]
	};
	const walls = { base: Array(6).fill(20_000), cand: total.cand.map((us) => us - 80_000) };
	const [row] = collection_rows('ts', 'parse', total, [
		{ name: 'wild', files: 1, bytes: 1, ...walls },
		{ name: 'other', files: 1, bytes: 1, base: Array(6).fill(40_000), cand: Array(6).fill(40_000) }
	]);
	ok(row!.excess_pct! > 3, String(row!.excess_pct));
	ok(row!.excess_pct! <= COLLECTION_EXCESS_ERRORS * row!.excess_error!);
	strictEqual(row!.reading, 'even');
});

test('a collection a speedup elsewhere left behind is not picked', () => {
	const { rows } = synthesize({ faster: { us: 80_000, pct: -10 }, same: { us: 20_000 } });
	ok(rows.same!.excess_pct! > 5);
	strictEqual(rows.same!.reading, 'even');
});

test('a rest under the floor is no control', () => {
	const { rows } = synthesize({ all: { us: 50_000, pct: 8 }, crumbs: { us: 500 } });
	strictEqual(rows.all!.reading, 'small');
});

test('one collection has no rest, so no rows', () => {
	deepStrictEqual(synthesize({ only: { us: 50_000, pct: 8 } }).all, []);
	deepStrictEqual(collection_lines([]), []);
});

test('a wall of zero leaves a row with no delta, never a throw', () => {
	const flat = Array(6).fill(10_000);
	const rows = collection_rows('strip', 'strip', { base: flat, cand: flat }, [
		{ name: 'zero', files: 1, bytes: 1, base: [0, 1, 1, 1, 1, 1], cand: Array(6).fill(1) },
		{
			name: 'rest',
			files: 1,
			bytes: 1,
			base: flat.map((us) => us - 1),
			cand: flat.map((us) => us - 1)
		}
	]);
	// `rest` too: the rest of the row beside it is the collection of zeros
	deepStrictEqual(readings(rows), ['small', 'small']);
	strictEqual(rows[0]!.wall_pct, null);
	strictEqual(rows[0]!.excess_pct, null);
});

const picked = (): CollectionRow =>
	synthesize({ rest: { us: 88_000 }, slow: { us: 12_000, pct: 5 } }).rows.slow!;

test('with_instructions confirms a pick, or leaves it unconfirmed', () => {
	const decide = (own_pct: number, rest_pct: number, row = picked()): CollectionReading => {
		const own = { base: 1000, cand: 1000 + own_pct * 10 };
		const total = { base: 10_000, cand: 9000 + rest_pct * 90 + own.cand };
		return with_instructions(row, own, total).reading;
	};
	strictEqual(decide(5, 0), 'warn');
	strictEqual(decide(0.6, 0), 'warn');
	// flat, or risen no further than the rest: layout, or a cost the graded row already shows
	strictEqual(decide(0.4, 0), 'unconfirmed');
	strictEqual(decide(5, 4.8), 'unconfirmed');
	// flat beside a rest that fell is not added work
	strictEqual(decide(0, -5), 'unconfirmed');
	// a wall far past what the count explains warns, whatever the count
	const far = { ...picked(), excess_pct: 20 };
	strictEqual(decide(0.4, 0, far), 'warn');
	strictEqual(decide(18, 0, far), 'warn');
	strictEqual(decide(0.4, 0, { ...picked(), excess_pct: 6.3 }), 'unconfirmed');
	strictEqual(decide(0.4, 0, { ...picked(), excess_pct: 6.5 }), 'warn');
	// a count that is all of the row's leaves no rest, and decides nothing
	const same = { base: 1000, cand: 1100 };
	const undecided = with_instructions(picked(), same, same);
	deepStrictEqual([undecided.reading, undecided.instructions_pct], ['warn', null]);
});

test('collection_lines names each picked row, warnings first, and says when there is none', () => {
	const slow = picked();
	const row = (
		collection: string,
		reading: CollectionReading,
		excess_pct: number,
		counts: [number, number] | null
	): CollectionRow => ({
		...slow,
		collection,
		reading,
		excess_pct,
		instructions_pct: counts?.[0] ?? null,
		rest_instructions_pct: counts?.[1] ?? null
	});
	const rows = [
		row('risen_alike', 'unconfirmed', 5, [5, 4.8]),
		row('flat', 'unconfirmed', 4, [0.1, 0]),
		row('uncounted', 'warn', 4, null),
		row('counted', 'warn', 6, [5, 0.1]),
		row('far', 'warn', 20, [0.6, 0]),
		row('quiet', 'even', 0, null)
	];
	const lines = collection_lines(rows);
	const tail = (line: string): string => line.slice(line.indexOf('); ') + 3);
	deepStrictEqual(
		lines.map((line) => [/ in (\w+):/.exec(line)![1], line.includes('⚠️'), tail(line)]),
		[
			[
				'far',
				true,
				'instructions +0.600%, the rest +0.000%, which leaves 19.400 points of the wall unexplained: a cost the count does not see, or layout — not graded'
			],
			[
				'counted',
				true,
				"instructions +5.000%, the rest +0.100%, a rise 4.900 points beyond the rest's — not graded"
			],
			['uncounted', true, 'instructions not counted, so this may be layout — not graded'],
			[
				'risen_alike',
				false,
				"instructions +5.000%, the rest +4.800%, no rise 0.5 points beyond the rest's: layout, or a cost the count does not see — unconfirmed, not graded"
			],
			[
				'flat',
				false,
				'instructions +0.100%, the rest +0.000%, no rise of 0.5%: layout, or a cost the count does not see — unconfirmed, not graded'
			]
		]
	);
	ok(lines[1]!.includes('Svelte format in counted: wall +5.'), lines[1]);
	deepStrictEqual(collection_lines([rows.at(-1)!]), [
		'perf:ab: collections: none slowed apart from the rest of its language'
	]);
});

test('read_collections takes the driver shape for its language, and refuses any other', () => {
	const item = { name: 'a', files: 1, bytes: 2, parse_us: 3 };
	const read = { name: 'a', files: 1, bytes: 2, parse_us: 3, work_us: 4 };
	deepStrictEqual(read_collections([{ ...item, format_us: 4 }], 'format_us'), [read]);
	deepStrictEqual(read_collections([{ ...item, strip_us: 4 }], 'strip_us'), [read]);
	throws(() => read_collections(undefined, 'format_us'), /no `collections` array/);
	throws(() => read_collections([{ ...item, strip_us: 4 }], 'format_us'), /no number `format_us`/);
	throws(() => read_collections([{ files: 1 }], 'format_us'), /no `name`/);
	throws(() => read_collections([null], 'format_us'), /no `name`/);
});
