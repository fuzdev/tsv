/**
 * `perf:ab`'s per-collection reading (`scripts/perf_ab.ts`): each graded row split by the
 * directory directly under the corpus its files are in, and a warning for a collection that
 * slowed where the rest of its language did not. A warning only: nothing here reaches a verdict,
 * the exit code or the rounds. No I/O, like `perf_ab_verdict.ts`.
 *
 * A row is one total over every collection, so a slowdown in code only one of them holds is
 * diluted by its share: 5% on a collection with 12% of the wall reads as 0.6%, and passes.
 *
 * The wall PICKS. A collection's reading is its EXCESS: its delta less the delta of the rest of
 * its language (the row's wall less the collection's), taken in the same round and then medianed,
 * so a change every collection shares, layout included, is no collection's excess. Picked is a
 * collection slower by more than `WALL_REGRESSION_PCT` itself (so one a speedup elsewhere merely
 * left behind is not), whose excess is over both `COLLECTION_EXCESS_PCT` and
 * `COLLECTION_EXCESS_ERRORS` times its own standard error. A collection, or a rest, under
 * `COLLECTION_FLOOR_US` is `small`: shown, never picked.
 *
 * The instruction count CONFIRMS. Layout moves per function, and collections weigh functions
 * differently, so layout alone can give one an excess. The run counts a picked collection by
 * itself: a rise of `INSTRUCTIONS_LAYOUT_PCT` or more, its own and beyond the rest's, confirms the
 * pick. Without one the pick is `unconfirmed`, printed with no warning sign, unless its wall runs
 * more than `COLLECTION_UNEXPLAINED_PCT` past what the count explains: that is more than layout is
 * taken to give, and a cache or branch cost shows in no count, so it still warns. With no count
 * the pick warns, said to be uncounted. The lines state the numbers and no cause the run did not
 * measure.
 *
 * @module
 */

import {
	format_pct,
	format_us,
	INSTRUCTIONS_LAYOUT_PCT,
	type Lang,
	LANG_LABELS,
	mad,
	median,
	median_error,
	pct_delta,
	type Phase,
	WALL_REGRESSION_PCT
} from './perf_ab_verdict.ts';

/** How far, in points, a collection's wall delta must exceed the rest of its language's to be
 * picked. Twice the row's threshold: a collection is a fraction of its row, so noise and layout
 * move it further. */
export const COLLECTION_EXCESS_PCT = 3;

/** How many of its own standard errors a picked collection's excess must exceed: a run reads a
 * few hundred collection rows, so a one-error excess turns up in every one. */
export const COLLECTION_EXCESS_ERRORS = 3;

/** The base wall, in µs, under which a collection (or the rest of its language) is never picked. */
export const COLLECTION_FLOOR_US = 1000;

/** How many points of a counted collection's excess its instructions may leave unexplained and
 * still read as unconfirmed. Twice the line that picks one: past it, layout is no answer to
 * assume. */
export const COLLECTION_UNEXPLAINED_PCT = 6;

/** The collection of the files directly under the corpus, as the drivers name it. */
export const LOOSE_FILES = '.';

/** One collection's part of one driver run, as the driver prints it. */
export interface CollectionRun {
	name: string;
	files: number;
	bytes: number;
	parse_us: number;
	/** The wall of the work after the parse: `format_us`, or the strip driver's `strip_us`. */
	work_us: number;
}

/** A driver's `collections`, its work wall under `work_field`. Throws on any other shape. */
export function read_collections(
	value: unknown,
	work_field: 'format_us' | 'strip_us'
): Array<CollectionRun> {
	if (!Array.isArray(value)) throw new TypeError('no `collections` array');
	return value.map((item: Record<string, unknown> | null) => {
		const number_of = (field: string): number => {
			const n = item?.[field];
			if (typeof n !== 'number') throw new TypeError(`a collection with no number \`${field}\``);
			return n;
		};
		const name = item?.name;
		if (typeof name !== 'string') throw new TypeError('a collection with no `name`');
		return {
			name,
			files: number_of('files'),
			bytes: number_of('bytes'),
			parse_us: number_of('parse_us'),
			work_us: number_of(work_field)
		};
	});
}

/** A wall sample per round on each side, index-aligned: round `r` of both ran back to back. */
export interface PairedWalls {
	base: ReadonlyArray<number>;
	cand: ReadonlyArray<number>;
}

/** One collection's walls for a row. */
export interface CollectionWalls extends PairedWalls {
	name: string;
	files: number;
	bytes: number;
}

/** `small` = under the floor, never picked; `even` = moves with the rest of its language;
 * `warn` = picked, and confirmed by its count, too far from it to be layout, or not counted;
 * `unconfirmed` = picked, on a count that shows no rise of its own. */
export type CollectionReading = 'small' | 'even' | 'warn' | 'unconfirmed';

export interface CollectionRow {
	lang: Lang;
	phase: Phase;
	collection: string;
	files: number;
	bytes: number;
	base_wall_us: number;
	cand_wall_us: number;
	/** The collection's share of the row's base wall. */
	share_pct: number;
	/** The median of the per-round paired deltas; this and the four below are null when a round
	 * gave the collection, or the rest, no wall to divide by. */
	wall_pct: number | null;
	/** The same for the rest of the language. */
	rest_wall_pct: number | null;
	/** The median of the per-round differences between the two deltas, in points. */
	excess_pct: number | null;
	/** The median absolute deviation of those differences. */
	excess_spread: number | null;
	/** The standard error of `excess_pct`. */
	excess_error: number | null;
	/** Null unless the collection was picked and counted, as is the rest's. */
	instructions_pct: number | null;
	rest_instructions_pct: number | null;
	reading: CollectionReading;
}

/** Read each collection of a row against the rest of it; `total` is the row's own walls. None for
 * a language in a single collection, which has no rest. */
export function collection_rows(
	lang: Lang,
	phase: Phase,
	total: PairedWalls,
	collections: ReadonlyArray<CollectionWalls>
): Array<CollectionRow> {
	if (collections.length < 2) return [];
	const total_base = median(total.base);
	return collections.map((walls) => {
		const rest_base = total.base.map((us, r) => us - walls.base[r]!);
		const rest_cand = total.cand.map((us, r) => us - walls.cand[r]!);
		const base_wall_us = median(walls.base);
		const row: CollectionRow = {
			lang,
			phase,
			collection: walls.name,
			files: walls.files,
			bytes: walls.bytes,
			base_wall_us,
			cand_wall_us: median(walls.cand),
			share_pct: (base_wall_us / total_base) * 100,
			wall_pct: null,
			rest_wall_pct: null,
			excess_pct: null,
			excess_spread: null,
			excess_error: null,
			instructions_pct: null,
			rest_instructions_pct: null,
			reading: 'small'
		};
		// a tiny file's strip column, a difference of two walls, can read zero
		if (![...walls.base, ...walls.cand, ...rest_base, ...rest_cand].every((us) => us > 0)) {
			return row;
		}
		const deltas = walls.base.map((us, r) => pct_delta(us, walls.cand[r]!));
		const rest_deltas = rest_base.map((us, r) => pct_delta(us, rest_cand[r]!));
		const excesses = deltas.map((delta, r) => delta - rest_deltas[r]!);
		const wall_pct = median(deltas);
		const excess_pct = median(excesses);
		const excess_spread = mad(excesses);
		const excess_error = median_error(excess_spread, excesses.length);
		const small = base_wall_us < COLLECTION_FLOOR_US || median(rest_base) < COLLECTION_FLOOR_US;
		const picked =
			wall_pct > WALL_REGRESSION_PCT &&
			excess_pct > COLLECTION_EXCESS_PCT &&
			excess_pct > COLLECTION_EXCESS_ERRORS * excess_error;
		return {
			...row,
			wall_pct,
			rest_wall_pct: median(rest_deltas),
			excess_pct,
			excess_spread,
			excess_error,
			reading: small ? 'small' : picked ? 'warn' : 'even'
		};
	});
}

/** Instructions per iteration on each side, fixed cost removed. */
export interface PairedInstructions {
	base: number;
	cand: number;
}

/** Read a picked row against its count, `total` being the whole row's; a count that leaves nothing
 * to divide by, the rest's included, decides nothing. */
export function with_instructions(
	row: CollectionRow,
	own: PairedInstructions,
	total: PairedInstructions
): CollectionRow {
	const rest = { base: total.base - own.base, cand: total.cand - own.cand };
	if (![own.base, own.cand, rest.base, rest.cand].every((n) => n > 0)) return row;
	const instructions_pct = pct_delta(own.base, own.cand);
	const rest_instructions_pct = pct_delta(rest.base, rest.cand);
	const { confirmed, unexplained } = count_reading(
		instructions_pct,
		rest_instructions_pct,
		row.excess_pct!
	);
	return {
		...row,
		instructions_pct,
		rest_instructions_pct,
		reading: confirmed || unexplained > COLLECTION_UNEXPLAINED_PCT ? 'warn' : 'unconfirmed'
	};
}

/** How far, in points, a counted row's instructions rose beyond the rest's, and how much of its
 * wall excess that leaves unexplained. */
function count_reading(
	instructions_pct: number,
	rest_instructions_pct: number,
	excess_pct: number
): { confirmed: boolean; beyond: number; unexplained: number } {
	const beyond = instructions_pct - rest_instructions_pct;
	return {
		confirmed: instructions_pct >= INSTRUCTIONS_LAYOUT_PCT && beyond >= INSTRUCTIONS_LAYOUT_PCT,
		beyond,
		unexplained: excess_pct - beyond
	};
}

/** What a picked row's count says, in the numbers measured. */
function count_text(row: CollectionRow): string {
	if (row.instructions_pct === null || row.rest_instructions_pct === null) {
		return 'instructions not counted, so this may be layout';
	}
	const { confirmed, beyond, unexplained } = count_reading(
		row.instructions_pct,
		row.rest_instructions_pct,
		row.excess_pct!
	);
	const counted =
		`instructions ${format_pct(row.instructions_pct)}, ` +
		`the rest ${format_pct(row.rest_instructions_pct)}`;
	if (unexplained > COLLECTION_UNEXPLAINED_PCT) {
		return (
			`${counted}, which leaves ${unexplained.toFixed(3)} points of the wall unexplained: ` +
			`a cost the count does not see, or layout`
		);
	}
	if (confirmed) return `${counted}, a rise ${beyond.toFixed(3)} points beyond the rest's`;
	const why =
		row.instructions_pct < INSTRUCTIONS_LAYOUT_PCT
			? `no rise of ${INSTRUCTIONS_LAYOUT_PCT}%`
			: `no rise ${INSTRUCTIONS_LAYOUT_PCT} points beyond the rest's`;
	return `${counted}, ${why}: layout, or a cost the count does not see`;
}

/** The report's lines for the rows that were picked, the warnings first, each largest excess
 * first; one line saying so when none was, and none at all without rows. */
export function collection_lines(rows: ReadonlyArray<CollectionRow>): Array<string> {
	if (rows.length === 0) return [];
	const of = (reading: CollectionReading): Array<CollectionRow> =>
		rows.filter((row) => row.reading === reading).sort((a, b) => b.excess_pct! - a.excess_pct!);
	const picked = [...of('warn'), ...of('unconfirmed')];
	if (picked.length === 0) {
		return ['perf:ab: collections: none slowed apart from the rest of its language'];
	}
	return picked.map(
		(row) =>
			`perf:ab: ${row.reading === 'warn' ? '⚠️  ' : ''}${LANG_LABELS[row.lang]} ${row.phase} in ` +
			`${row.collection}: wall ${format_pct(row.wall_pct!)}, the rest ` +
			`${format_pct(row.rest_wall_pct!)} (${row.excess_pct!.toFixed(3)} ` +
			`±${row.excess_spread!.toFixed(3)} points apart; ${format_us(row.base_wall_us)}, ` +
			`${row.share_pct.toFixed(1)}% of the row); ${count_text(row)} — ` +
			`${row.reading === 'warn' ? 'not graded' : 'unconfirmed, not graded'}`
	);
}
