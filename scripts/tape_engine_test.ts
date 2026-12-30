/**
 * `crates/tsv_wasm/npm/tape_engine.js`'s wording of a tape the decoder refuses: a header naming
 * another format version or shape list than the decoder's is a version skew between the engine
 * and the decoder, any other refusal an internal error — each with the decoder's own error as
 * its `cause`. The tapes are hand-made headers over raw exports that return them, so no engine
 * is loaded.
 */

import { deepStrictEqual, ok, strictEqual, throws } from 'node:assert';
import { runInNewContext } from 'node:vm';
import { test } from 'vitest';

import {
	SHAPES_HASH,
	TAPE_FORMAT_VERSION,
	TAPE_MAGIC
} from '../crates/tsv_wasm/npm/tape_decode.js';
import { create_tape_parse } from '../crates/tsv_wasm/npm/tape_engine.js';

/** A body-less, pool-less tape header: its eight words, the first three as given. */
const header = (magic: number, version: number, hash: number): Uint32Array =>
	new Uint32Array([magic, version, hash, 0, 0, 0, 0, 0]);

/** Parse `source` as TypeScript through an engine whose raw tape export returns `returned`. */
const parse_returning = (returned: unknown): unknown =>
	create_tape_parse({ typescript: () => returned }).typescript!('x');

const hex = (word: number): string => `0x${(word >>> 0).toString(16).padStart(8, '0')}`;

test('a tape of another format version is a version skew, naming both sides', () => {
	throws(
		() => parse_returning(header(TAPE_MAGIC, TAPE_FORMAT_VERSION + 1, SHAPES_HASH)),
		(e: Error) => {
			ok(e.message.startsWith('tape version skew: '), e.message);
			ok(e.message.includes(`tape format ${TAPE_FORMAT_VERSION + 1} with shapes`), e.message);
			ok(e.message.includes(`reads format ${TAPE_FORMAT_VERSION} with shapes`), e.message);
			ok(e.message.includes('different releases'), e.message);
			ok(e.cause instanceof Error && e.cause.message.startsWith('tape: format version'));
			return true;
		}
	);
});

test('the source type and the dialect reach the raw export', () => {
	const calls: Array<Array<unknown>> = [];
	const failure = { ok: false };
	const engine = create_tape_parse({
		typescript: (...args: Array<unknown>) => {
			calls.push(args);
			return failure;
		}
	});
	strictEqual(engine.typescript!('x', 'script', 'js', true), failure);
	engine.typescript!('x');
	deepStrictEqual(calls, [
		['x', 'script', 'js'],
		['x', undefined, undefined]
	]);
});

test('a tape of another shape list is a version skew, naming both hashes', () => {
	const other = (SHAPES_HASH ^ 1) >>> 0;
	throws(
		() => parse_returning(header(TAPE_MAGIC, TAPE_FORMAT_VERSION, other)),
		(e: Error) => {
			ok(e.message.startsWith('tape version skew: '), e.message);
			ok(e.message.includes(`with shapes ${hex(other)}, but`), e.message);
			ok(e.message.includes(`with shapes ${hex(SHAPES_HASH)} —`), e.message);
			ok(e.cause instanceof Error && e.cause.message.includes('SHAPES_HASH'));
			return true;
		}
	);
});

test('any other refusal is an internal error', () => {
	// not a tape at all: no magic, whatever its version words say
	throws(
		() => parse_returning(header(0, TAPE_FORMAT_VERSION + 1, SHAPES_HASH)),
		(e: Error) => {
			strictEqual(e.message, 'internal error: the engine returned a tape that does not decode');
			ok(e.cause instanceof Error && e.cause.message.includes('bad magic'));
			return true;
		}
	);
	// this release's header over a body the decoder refuses
	throws(
		() => parse_returning(header(TAPE_MAGIC, TAPE_FORMAT_VERSION, SHAPES_HASH)),
		(e: Error) => {
			strictEqual(e.message, 'internal error: the engine returned a tape that does not decode');
			return true;
		}
	);
});

test('a returned failure passes through untouched', () => {
	const failure = { ok: false, error: { kind: 'parse' } };
	strictEqual(parse_returning(failure), failure);
});

test('a tape built in another realm is still decoded, not handed back as the product', () => {
	const words = [TAPE_MAGIC, TAPE_FORMAT_VERSION + 1, SHAPES_HASH, 0, 0, 0, 0, 0];
	const foreign = runInNewContext('new Uint32Array(words)', { words }) as Uint32Array;
	ok(!(foreign instanceof Uint32Array));
	throws(
		() => parse_returning(foreign),
		(e: Error) => e.message.startsWith('tape version skew: ')
	);
});
