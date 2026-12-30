/**
 * The one buffer the addon writes every tape into - internal, in no `exports` entry.
 * `reuse_tape_buffer` wraps the raw `parse_tape_<lang>` exports so each call hands the addon
 * this module's buffer: a tape that fits is written into it, and comes back as a
 * `Uint32Array` view of its first words; one that does not comes back as a fresh
 * `Uint32Array`, as it would with no buffer, and the buffer grows for the next call.
 *
 * The view is the tape only until the next call. That is safe because the one reader,
 * `tape_engine.js`, decodes it at once, calling nothing in between, and the decoder copies every
 * value it builds off the tape and drops its views when the decode ends: no result, failure or
 * thrown error holds a view, so no tape outlives the call that made it.
 *
 * Retention: the buffer is a `Buffer` V8 owns (no finalizer, nothing external), one per module
 * instance - so one per isolate, each worker holding its own - allocated after the first parse,
 * shared by every language. It grows to the next power of two at least the largest tape seen,
 * from `TAPE_BUFFER_MIN_BYTES`, never past `TAPE_BUFFER_CAP_BYTES` - a tape past the cap is
 * copied fresh every call - and never shrinks, like the parked sink the addon writes the tape
 * into first. A `Buffer` rather than any `Uint8Array` because napi-rs lends a `Buffer`'s bytes to
 * Rust safely, and a typed array's only through `unsafe`.
 *
 * @module
 */

import { Buffer } from 'node:buffer';

/** The smallest buffer kept: the first allocation's floor. */
export const TAPE_BUFFER_MIN_BYTES = 1 << 16;

/** The largest buffer kept: a tape past it is copied into a fresh array every call. */
export const TAPE_BUFFER_CAP_BYTES = 1 << 24;

/**
 * Wrap each language's raw tape export over one shared buffer.
 *
 * @param {Record<string, (source: string, source_type?: string, dialect?: string, into?: Buffer) => unknown>} parse_tape -
 * 	each language's raw `parse_tape_<lang>`
 * @returns {Record<string, (source: string, source_type?: string, dialect?: string) => unknown>} each language's
 * 	`(source, source_type?, dialect?) => Uint32Array | failure`, the shape `create_tape_parse` takes
 */
export function reuse_tape_buffer(parse_tape) {
	/** @type {Buffer | undefined} */
	let bytes;
	let words = new Uint32Array(0);
	/** @param {number} needed - the byte length of a tape that did not fit */
	const grow = (needed) => {
		// an addon that ignores the buffer returns a fresh array that fits it: no growth
		if (bytes !== undefined && bytes.byteLength >= needed) return;
		let size = Math.max(TAPE_BUFFER_MIN_BYTES, bytes === undefined ? 0 : bytes.byteLength * 2);
		while (size < needed) size *= 2;
		if (size > TAPE_BUFFER_CAP_BYTES) return;
		bytes = Buffer.alloc(size);
		words = new Uint32Array(bytes.buffer, bytes.byteOffset, size / 4);
	};
	/** @type {Record<string, (source: string, source_type?: string, dialect?: string) => unknown>} */
	const wrapped = {};
	for (const [language, raw] of Object.entries(parse_tape)) {
		wrapped[language] = (source, source_type, dialect) => {
			const returned = raw(source, source_type, dialect, bytes);
			// the addon wrote the tape into the buffer and returned its word count
			if (typeof returned === 'number') return words.subarray(0, returned);
			if (ArrayBuffer.isView(returned)) grow(returned.byteLength);
			return returned;
		};
	}
	return wrapped;
}
