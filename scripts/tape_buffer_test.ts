/**
 * `crates/tsv_napi/npm/tape_buffer.js`'s policy for the one buffer the native loader hands the
 * addon: what each call passes, what a fitting and an unfitting tape come back as, how the
 * buffer grows (powers of two from `TAPE_BUFFER_MIN_BYTES`, never past `TAPE_BUFFER_CAP_BYTES`,
 * never shrinking) and that the three languages share it. The raw exports are fakes that play
 * the addon's contract, so no engine is loaded; `scripts/test_napi_npm.ts` holds the real addon
 * to the same contract.
 */

import { deepStrictEqual, ok, strictEqual } from 'node:assert';
import { Buffer } from 'node:buffer';
import { test } from 'vitest';

import {
	reuse_tape_buffer,
	TAPE_BUFFER_CAP_BYTES,
	TAPE_BUFFER_MIN_BYTES
} from '../crates/tsv_napi/npm/tape_buffer.js';

/**
 * A fake raw export playing the addon's contract over a tape of `words` words, each word its
 * index plus `seed`: written into `into` when it fits (returning the count), else a fresh array.
 * Records the buffer each call was handed.
 */
const fake = () => {
	const handed: Array<Buffer | undefined> = [];
	let words = 0;
	let seed = 0;
	const raw = (
		_source: string,
		_source_type?: string,
		_dialect?: string,
		into?: Buffer
	): unknown => {
		handed.push(into);
		const tape = Uint32Array.from({ length: words }, (_, k) => k + seed);
		if (into !== undefined && into.byteLength >= tape.byteLength) {
			new Uint32Array(into.buffer, into.byteOffset, words).set(tape);
			return words;
		}
		return tape;
	};
	return {
		raw,
		handed,
		next: (count: number, next_seed = 0) => {
			words = count;
			seed = next_seed;
		}
	};
};

const expected = (count: number, seed = 0) =>
	Uint32Array.from({ length: count }, (_, k) => k + seed);

test('the first call has no buffer and returns the fresh tape; the next is handed the floor', () => {
	const f = fake();
	const parse = reuse_tape_buffer({ typescript: f.raw }).typescript!;
	f.next(10);
	deepStrictEqual(parse('a'), expected(10));
	strictEqual(f.handed[0], undefined);
	f.next(20, 7);
	deepStrictEqual(parse('b'), expected(20, 7));
	ok(f.handed[1] instanceof Buffer);
	strictEqual(f.handed[1].byteLength, TAPE_BUFFER_MIN_BYTES);
});

test('a fitting tape is a view of exactly its words in the shared buffer', () => {
	const f = fake();
	const parse = reuse_tape_buffer({ typescript: f.raw }).typescript!;
	f.next(1);
	parse('warm');
	f.next(5, 3);
	const view = parse('x') as Uint32Array;
	deepStrictEqual(view, expected(5, 3));
	strictEqual(view.length, 5);
	strictEqual(view.buffer, f.handed[1]!.buffer);
	strictEqual(view.byteOffset % 4, 0);
});

test('an unfitting tape grows the buffer to the next power of two, and it never shrinks', () => {
	const f = fake();
	const parse = reuse_tape_buffer({ typescript: f.raw }).typescript!;
	f.next(1);
	parse('warm');
	const big = TAPE_BUFFER_MIN_BYTES * 3;
	f.next(big / 4, 1);
	deepStrictEqual(parse('big'), expected(big / 4, 1));
	f.next(1);
	parse('small');
	strictEqual(f.handed.at(-1)!.byteLength, TAPE_BUFFER_MIN_BYTES * 4);
	f.next(big / 4, 2);
	const view = parse('big again') as Uint32Array;
	deepStrictEqual(view, expected(big / 4, 2));
	strictEqual(view.buffer, f.handed.at(-1)!.buffer);
	f.next(1);
	parse('small again');
	strictEqual(f.handed.at(-1)!.byteLength, TAPE_BUFFER_MIN_BYTES * 4);
});

test('a tape past the cap is a fresh array every call, and the buffer stays as it was', () => {
	const f = fake();
	const parse = reuse_tape_buffer({ typescript: f.raw }).typescript!;
	f.next(1);
	parse('warm');
	const past = TAPE_BUFFER_CAP_BYTES / 4 + 1;
	f.next(past);
	strictEqual((parse('huge') as Uint32Array).length, past);
	f.next(past);
	strictEqual((parse('huge again') as Uint32Array).length, past);
	strictEqual(f.handed.at(-1)!.byteLength, TAPE_BUFFER_MIN_BYTES);
	f.next(TAPE_BUFFER_CAP_BYTES / 4);
	parse('at the cap');
	f.next(1);
	parse('after');
	strictEqual(f.handed.at(-1)!.byteLength, TAPE_BUFFER_CAP_BYTES);
});

test('the languages share one buffer, and a failure passes through untouched', () => {
	const ts = fake();
	const css = fake();
	const failure = { ok: false, error: { kind: 'parse' } };
	const wrapped = reuse_tape_buffer({
		typescript: ts.raw,
		css: css.raw,
		svelte: () => failure
	});
	ts.next(1);
	wrapped.typescript!('a');
	css.next(1);
	wrapped.css!('b');
	ok(css.handed[0] instanceof Buffer);
	strictEqual(wrapped.svelte!('c'), failure);
	ts.next(1);
	wrapped.typescript!('d');
	strictEqual(ts.handed[1], css.handed[0]);
});

test('the source type and the dialect reach the addon, ahead of the buffer', () => {
	const calls: Array<Array<unknown>> = [];
	const parse = reuse_tape_buffer({
		typescript: (_source: string, source_type?: string, dialect?: string, into?: Buffer) => {
			calls.push([source_type, dialect, into instanceof Buffer]);
			return expected(8);
		}
	}).typescript!;
	parse('a', 'script', 'js');
	parse('a', undefined, 'ts');
	parse('a');
	deepStrictEqual(calls, [
		['script', 'js', false],
		[undefined, 'ts', true],
		[undefined, undefined, true]
	]);
});

test('an addon that ignores the buffer leaves it as it was', () => {
	const handed: Array<Buffer | undefined> = [];
	const parse = reuse_tape_buffer({
		typescript: (_source: string, _source_type?: string, _dialect?: string, into?: Buffer) => {
			handed.push(into);
			return expected(8);
		}
	}).typescript!;
	for (let k = 0; k < 4; k++) deepStrictEqual(parse('a'), expected(8));
	strictEqual(handed[0], undefined);
	ok(handed[1] instanceof Buffer);
	strictEqual(handed[1].byteLength, TAPE_BUFFER_MIN_BYTES);
	strictEqual(handed[3]!.byteLength, TAPE_BUFFER_MIN_BYTES);
	ok(handed[3] === handed[1], 'the same buffer every call');
});
