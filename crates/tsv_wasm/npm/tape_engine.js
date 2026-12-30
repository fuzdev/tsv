/**
 * The tape route of the parse family: an engine's raw `parse_tape_<lang>` exports, decoded
 * into the object `parse_<lang>` returns - the `engine.parse` table `create_parse_api`
 * (`api_parse.js`) takes. The binary parse wire is specified in `docs/tape_format.md`;
 * the decoder (`tape_decode.js`) is generated from the AST schema table.
 *
 * A raw tape export returns the tape as a `Uint32Array` - padded to a whole word, its exact
 * bytes the header's length (`tape_bytes`) - or the `{ok: false, error}` every parse export
 * returns, which passes through untouched for the facade's `read_failure` to check. The
 * `Uint32Array` is 4-aligned by its type: over the native addon it is a view of the buffer
 * the loader reuses for every tape (or a copy the engine owns, for one past it), over the WASM
 * engine a view of the instance's linear memory - either valid only until the next call - so
 * the tape is decoded here, at once, calling nothing in between.
 *
 * The tape's offsets index the text the wire's do: the caller's source for TypeScript, the
 * source less a leading U+FEFF for Svelte and CSS, whose wires elide it as Svelte's
 * `parse` and `parseCss` do (`locations_core.js`'s `indexed_text`, the rule `locations.js`
 * reads a source by too). A decode that fails is never the caller's source: a tape whose header
 * names another format version or shape list than the decoder's (`TAPE_FORMAT_VERSION`,
 * `SHAPES_HASH`) is a version skew - the engine and the decoder come from two releases - and
 * throws a plain `Error` saying so with both sides' values; any other is an engine bug, thrown
 * as an internal error. Either carries the decoder's own error as its `cause`.
 *
 * `locations: true` decodes the same tape in the decoder's loc mode, under the language's line
 * rule: the tree `JSON.parse` makes of `tsv parse --locations`'s JSON, `loc` right after `end`
 * and a Svelte `name_loc` right after `name` - no second walk over the tree. In either mode a
 * regex literal's `value` is acorn's `RegExp` (`null` where the host refuses it) and a BigInt
 * literal's a `bigint`, which the JSON wire spells `{}` and digits.
 *
 * Its own module, beside the decoder it imports, so only an entry that publishes the parse
 * family loads either (the packages' `./parse` entries).
 *
 * @module
 */

import { indexed_text } from './locations_core.js';
import { decode_tape, SHAPES_HASH, TAPE_FORMAT_VERSION, TAPE_MAGIC } from './tape_decode.js';

/** The tape header's length in bytes (`docs/tape_format.md#layout`). */
const HEADER_BYTES = 32;

/**
 * Build the `engine.parse` table over an engine's raw tape exports, keyed by language.
 *
 * @param {Record<string, (source: string, source_type?: string, dialect?: string) => unknown>} parse_tape -
 * 	each language's raw `parse_tape_<lang>`, keyed by `locations.js`'s language names
 * @returns {Record<string, (source: string, source_type?: string, dialect?: string, locations?: boolean) => unknown>}
 * 	each language's `(source, source_type?, dialect?, locations?) => {ok: true, ast} | failure`
 */
export function create_tape_parse(parse_tape) {
	/** @type {Record<string, (source: string, source_type?: string, dialect?: string, locations?: boolean) => unknown>} */
	const engine = {};
	for (const [language, raw] of Object.entries(parse_tape)) {
		const document = /** @type {'typescript' | 'svelte' | 'css'} */ (language);
		engine[language] = (source, source_type, dialect, locations) => {
			const returned = raw(source, source_type, dialect);
			// a tape is told from a failure without `instanceof`: the addon builds its
			// `Uint32Array` in Node's main realm, and a caller in another (vitest's, jsdom's)
			// holds a different `Uint32Array`
			if (!ArrayBuffer.isView(returned)) return returned;
			let ast;
			try {
				ast = decode_tape(
					tape_bytes(returned),
					indexed_text(source, document),
					locations === true ? document : undefined
				);
			} catch (cause) {
				throw new Error(decode_failure_message(returned), { cause });
			}
			return { ok: true, ast };
		};
	}
	return engine;
}

/**
 * What a tape the decoder refused is: a version skew when its header is a tape's (the magic) but
 * names another format version or shape list than this decoder's, an internal error otherwise.
 *
 * @param {Uint32Array} words
 * @returns {string}
 */
function decode_failure_message(words) {
	if (
		words.length >= 3 &&
		words[0] === TAPE_MAGIC &&
		(words[1] !== TAPE_FORMAT_VERSION || words[2] !== SHAPES_HASH)
	) {
		return (
			`tape version skew: the engine wrote tape format ${words[1]} with shapes ${hex(words[2])}, ` +
			`but this package's decoder reads format ${TAPE_FORMAT_VERSION} with shapes ` +
			`${hex(SHAPES_HASH)} \u2014 the engine and the decoder come from different releases; ` +
			`reinstall so their versions match`
		);
	}
	return 'internal error: the engine returned a tape that does not decode';
}

/** @param {number} word */
const hex = (word) => `0x${(word >>> 0).toString(16).padStart(8, '0')}`;

/**
 * The tape's exact bytes over the words an engine returned: the header, the body's words
 * and the pool's bytes (header words 3 and 4), the last word's padding left out.
 *
 * @param {Uint32Array} words
 * @returns {Uint8Array}
 * @throws Error when the words are too few for the length their header names
 */
function tape_bytes(words) {
	const length = words.length < 8 ? -1 : HEADER_BYTES + words[3] * 4 + words[4];
	if (length < HEADER_BYTES || length > words.byteLength) {
		throw new Error(`tape: ${words.byteLength} bytes cannot hold the tape its header names`);
	}
	return new Uint8Array(words.buffer, words.byteOffset, length);
}
