/**
 * FFI bindings to native tsv library
 *
 * Uses Deno.dlopen to call the Rust library directly for maximum performance.
 *
 * The `parse` and `format` rows call the published API over these entry points — the
 * packages' facade, taken as it is over the N-API addon: `parse_<lang>` decodes the tape
 * `tsv_parse_tape_<lang>` returns (`call_ffi_tape`). The JSON wire `tsv_parse_<lang>` returns
 * (`call_ffi`), which no npm package publishes, rides the engine table for the tape probe's
 * tree comparison and the PGO training. No npm package ships the C FFI, so this is
 * the facade tsv WOULD publish over it; see `lib/tsv_api.ts`.
 */

import { ffi_loaded_path, ffi_rebuild_task } from './tsv_artifacts.ts';
import { type EngineFn, TsvBinding } from './tsv_api.ts';
import type { InitScope } from './types.ts';

// FFI symbol definitions.
//
// The source and out-length arguments are passed as explicit `pointer`s
// rather than the `buffer` parameter type. Deno 2.8's `buffer` fast-call
// marshalling intermittently handed the native side a stale/wrong source
// pointer under memory pressure (e.g. mid a long corpus/benchmark run with
// prettier and other WASM modules active), so the formatter read corrupted
// input and silently dropped content — a non-deterministic false data-loss
// signal. The native `.so` is correct (verified byte-for-byte from Python
// ctypes, which passes immovable `bytes`); the bug is in Deno's buffer path.
//
// The pointers come from persistent marshalling buffers created in `init()`
// and grown (source/result) only when a larger file arrives: taking a pointer
// with `Deno.UnsafePointer.of` externalizes the array's backing store, and V8
// never relocates an externalized backing store (probe-verified stable across
// forced full GCs, including for sub-64-byte arrays whose stores start
// on-heap). So each pointer is taken once per (re)allocation, warm calls do no
// per-call allocation or pointer-taking, and there is no per-call GC interplay
// left for the buffer bug to exploit. The original `buffer`-path corruption no
// longer reproduces on current Deno under synthetic pressure (50k+ calls,
// churn + ballast + resident WASM); the explicit-pointer path is retained as
// defense-in-depth, and the corpus compare independently self-verifies any
// SAFETY finding by re-running the native format (see
// `corpus_compare_format.ts`).
// Every entry point has the same C signature — `(source_ptr, source_len, source_type,
// dialect, out_len, out_status) -> payload_ptr` — so the table is one shape per name,
// with no goal-aware variants to keep in step. `source_type` is 0 = module,
// 1 = script, 2 = unspecified (the format exports alone); Svelte and CSS reject code 1
// rather than ignoring it. `dialect` is 0 = ts, 1 = js, which Svelte and CSS reject too.
// Nothing checks this list against the library, and a wrong count is no load error, so change
// it with the crate. The tape family's
// payloads (the tape, or its error) are word allocations freed by `tsv_free_tape`, every
// other payload a byte allocation freed by `tsv_free` — `*out_len` a byte length either way.
const ENTRY_POINT = {
	parameters: ['pointer', 'usize', 'u32', 'u32', 'pointer', 'pointer'],
	result: 'pointer'
} as const;

const symbols = {
	tsv_parse_svelte: ENTRY_POINT,
	tsv_parse_tape_svelte: ENTRY_POINT,
	tsv_parse_internal_svelte: ENTRY_POINT,
	tsv_format_svelte: ENTRY_POINT,
	tsv_parse_typescript: ENTRY_POINT,
	tsv_parse_tape_typescript: ENTRY_POINT,
	tsv_parse_internal_typescript: ENTRY_POINT,
	tsv_format_typescript: ENTRY_POINT,
	tsv_parse_css: ENTRY_POINT,
	tsv_parse_tape_css: ENTRY_POINT,
	tsv_parse_internal_css: ENTRY_POINT,
	tsv_format_css: ENTRY_POINT,
	tsv_free: {
		parameters: ['pointer', 'usize'],
		result: 'void'
	},
	tsv_free_tape: {
		parameters: ['pointer', 'usize'],
		result: 'void'
	}
} as const;

/** `*out_status` after a call that produced its payload (`tsv_ffi`'s `TSV_STATUS_OK`). */
const STATUS_OK = 0;

/**
 * Written into `out_status` BEFORE every call, so an export that returns without
 * writing it fails loudly here instead of inheriting the previous call's verdict.
 *
 * The buffer is persistent (see `MarshalState`), and every value the native side
 * can legitimately write is small, so a stale slot otherwise reads as whatever the
 * last call said — `STATUS_OK` after any success. The reject probe covers the four
 * Svelte operations at init; this covers every export on every call, for one store.
 * `tsv_ffi`'s own `call_raw` test helper seeds `u32::MAX` for the same reason.
 */
const STATUS_UNWRITTEN = 0xffffffff;

/** The C-ABI source-type codes (`tsv_ffi`'s `SOURCE_TYPE_*` consts, restated here — there is no header). `UNSPECIFIED` says
 * the caller named no source type — accepted by the FORMAT exports alone, which
 * answer it with the module grammar retried as a script. */
const GOAL_MODULE = 0;
const GOAL_SCRIPT = 1;
const GOAL_UNSPECIFIED = 2;

/** The parse exports' code for `goal`: they refuse `UNSPECIFIED`, so an unset goal
 * is the module default the AST's `sourceType` would claim anyway. A `string` since
 * that is how the facade hands a source type to an engine (`EngineFn`), already
 * graded to `'script'` or `'module'`. */
const parse_source_type_code = (goal: string | undefined): number =>
	goal === 'script' ? GOAL_SCRIPT : GOAL_MODULE;

/** The format exports' code for `source_type`: an unset one stays unset. The format
 * rows name none — the shipped default on every surface (`tsv format <path>`, an
 * editor's bare `format_typescript`), and the only code that reaches the
 * module-then-script fallback. Every corpus the perf surface measures is module-valid,
 * so the retry never runs there; the format-conformance corpus is where it earns its
 * keep. */
const format_source_type_code = (source_type: string | undefined): number =>
	source_type === undefined ? GOAL_UNSPECIFIED : parse_source_type_code(source_type);

/** The C-ABI dialect codes (`tsv_ffi`'s `DIALECT_*` consts). */
const DIALECT_TS = 0;
const DIALECT_JS = 1;

/** The code for `dialect`, already graded to `'js'` or `'ts'` by the facade: an unset one is
 * TypeScript, as on every surface. */
const to_dialect_code = (dialect: string | undefined): number =>
	dialect === 'js' ? DIALECT_JS : DIALECT_TS;

type FfiFn = (
	source: Deno.PointerValue,
	len: number | bigint,
	goal: number,
	dialect: number,
	out_len: Deno.PointerValue,
	out_status: Deno.PointerValue
) => Deno.PointerValue;
type LibSymbols = Deno.DynamicLibrary<typeof symbols>['symbols'];

/** Persistent marshalling buffers + their externalized pointers (see the `symbols` comment). */
interface MarshalState {
	/** Receives the output byte length; written by the native side through `out_len_ptr`. */
	out_len_buffer: BigUint64Array;
	out_len_ptr: Deno.PointerValue;
	/**
	 * Receives the call's verdict (`STATUS_OK` or not), written through
	 * `out_status_ptr` alongside `out_len`. This — never the payload's shape — is
	 * what tells a refusal from a formatted file; see `lib/reject_probe.ts`.
	 *
	 * Persistent like the rest, so `call_ffi` seeds `STATUS_UNWRITTEN` before every
	 * call rather than reading whatever the last one left.
	 */
	out_status_buffer: Uint32Array;
	out_status_ptr: Deno.PointerValue;
	/** Grow-only UTF-8 staging for the source; re-pointed only on growth. */
	source_buffer: Uint8Array;
	source_ptr: Deno.PointerValue;
	/**
	 * Grow-only staging for the result copy-out (no pointer needed — `copyInto` takes the
	 * view). A fresh `ArrayBuffer` at offset 0 of a capacity that is a power of two times
	 * `INITIAL_BUFFER_CAPACITY`, so a tape copied in is 4-aligned and is handed on as a
	 * `Uint32Array` over it with no copy — valid until the next call, which the facade's
	 * decode never outlives.
	 */
	result_buffer: Uint8Array;
}

/** Grow-only sizing: double `current` until it holds `needed`. */
const next_capacity = (needed: number, current: number): number => {
	let cap = current;
	while (cap < needed) cap *= 2;
	return cap;
};

const INITIAL_BUFFER_CAPACITY = 1 << 16;

/**
 * Throw the error a non-OK payload carries: `error_result`'s compact `serde_json` object.
 * Parsed only once the status has already said this is an error, so a formatted file never
 * reaches `JSON.parse` — the loose prefix test this replaced ran one over a whole `{#if …}`
 * file's output on every timed call.
 */
const throw_payload_error = (payload: string): never => {
	let parsed;
	try {
		parsed = JSON.parse(payload);
	} catch {
		throw new Error(`tsv reported an error with an unparseable payload: ${payload}`);
	}
	throw new Error(parsed.error ?? payload);
};

export class NativeImplementation extends TsvBinding {
	/**
	 * @param lib_path - a library to load in place of the one `ffi_loaded_path` names — the PGO
	 * pipeline drives an instrumented build and a plain one through this class
	 * (`scripts/pgo/ffi_ops.ts`), so they are called exactly as the bench row calls its own
	 */
	constructor(lib_path?: string) {
		super();
		this.lib_path = lib_path;
	}

	private readonly lib_path: string | undefined;

	private _lib: Deno.DynamicLibrary<typeof symbols> | null = null;
	private _marshal: MarshalState | null = null;
	private encoder = new TextEncoder();
	private decoder = new TextDecoder();

	/** Get initialized library or throw */
	private get lib(): Deno.DynamicLibrary<typeof symbols> {
		if (!this._lib) throw new Error('Native library not initialized');
		return this._lib;
	}

	/** Get symbols with proper typing */
	private get symbols(): LibSymbols {
		return this.lib.symbols;
	}

	async init(scope?: InitScope): Promise<void> {
		const lib_path = this.lib_path ?? ffi_loaded_path(Deno.env.get('TSV_FFI_PROFILE'));
		const rebuild =
			this.lib_path === undefined
				? ffi_rebuild_task(Deno.env.get('TSV_FFI_PROFILE'))
				: `rebuild ${lib_path}`;
		try {
			await Deno.stat(lib_path);
		} catch {
			throw new Error(`Native library not found at ${lib_path}. Run '${rebuild}' first.`);
		}

		this._lib = Deno.dlopen(lib_path, symbols);

		// Explicit `ArrayBuffer` backing so the stores are materialized off-heap
		// up front; the `UnsafePointer.of` calls externalize them, after which V8
		// never relocates them (see the `symbols` comment). The buffers live on
		// the instance, so they stay trivially reachable across every call.
		const out_len_buffer = new BigUint64Array(new ArrayBuffer(8));
		const out_status_buffer = new Uint32Array(new ArrayBuffer(4));
		const source_buffer = new Uint8Array(new ArrayBuffer(INITIAL_BUFFER_CAPACITY));
		this._marshal = {
			out_len_buffer,
			out_len_ptr: Deno.UnsafePointer.of(out_len_buffer),
			out_status_buffer,
			out_status_ptr: Deno.UnsafePointer.of(out_status_buffer),
			source_buffer,
			source_ptr: Deno.UnsafePointer.of(source_buffer),
			result_buffer: new Uint8Array(new ArrayBuffer(INITIAL_BUFFER_CAPACITY))
		};

		// Every entry point as a flat `(source, source_type?, dialect?) => …` — the shape the other two
		// bindings export: the tape entry points as the words beneath the facade's
		// `parse_<lang>`, the JSON ones (the span-only wire, as a string) as the engine's
		// `parse_json`, which no package publishes. A `parse_internal` payload is empty.
		const tape =
			(fn: FfiFn): EngineFn<Uint32Array> =>
			(source, source_type, dialect) =>
				this.call_ffi_tape(
					fn,
					source,
					parse_source_type_code(source_type),
					to_dialect_code(dialect)
				);
		const parse =
			(fn: FfiFn): EngineFn<string> =>
			(source, source_type, dialect) =>
				this.call_ffi(fn, source, parse_source_type_code(source_type), to_dialect_code(dialect));
		const format =
			(fn: FfiFn): EngineFn<string> =>
			(source, source_type, dialect) =>
				this.call_ffi(fn, source, format_source_type_code(source_type), to_dialect_code(dialect));
		this.bind({
			parse_tape: {
				svelte: tape(this.symbols.tsv_parse_tape_svelte as FfiFn),
				typescript: tape(this.symbols.tsv_parse_tape_typescript as FfiFn),
				css: tape(this.symbols.tsv_parse_tape_css as FfiFn)
			},
			parse_json: {
				svelte: parse(this.symbols.tsv_parse_svelte as FfiFn),
				typescript: parse(this.symbols.tsv_parse_typescript as FfiFn),
				css: parse(this.symbols.tsv_parse_css as FfiFn)
			},
			format: {
				svelte: format(this.symbols.tsv_format_svelte as FfiFn),
				typescript: format(this.symbols.tsv_format_typescript as FfiFn),
				css: format(this.symbols.tsv_format_css as FfiFn)
			},
			parse_internal: {
				svelte: parse(this.symbols.tsv_parse_internal_svelte as FfiFn),
				typescript: parse(this.symbols.tsv_parse_internal_typescript as FfiFn),
				css: parse(this.symbols.tsv_parse_internal_css as FfiFn)
			}
		});

		// This binding returns a payload either way, so the `out_status` word is the
		// only thing that tells a refusal from a formatted file — the reject probe is
		// what proves it still fires. And the parse wire is span-only, so a stale
		// library whose parse still emits `loc` can't be timed as the span-only default, and
		// it runs through the tape, decoding to the wire's tree.
		this.probe('tsv (FFI)', { path: lib_path, rebuild }, scope);
	}

	/**
	 * Drive one byte-payload entry point at the goal and dialect the codes name and return its
	 * payload as text, throwing when the call reported an error.
	 *
	 * The verdict comes from `out_status`, read as one typed-array load the moment
	 * the call returns. It used to come from a `startsWith('{"error"')` test on the
	 * decoded payload — sound only because tsv normalizes strings to single quotes,
	 * i.e. a correctness dependency on a STYLE setting, over a channel that carries
	 * arbitrary formatted source (`lib/reject_probe.ts`).
	 */
	private call_ffi(
		fn: FfiFn,
		source: string,
		source_type_code: number,
		dialect_code: number
	): string {
		const ptr = this.invoke(fn, source, source_type_code, dialect_code);
		const m = this._marshal!;
		const status = m.out_status_buffer[0];
		const len = m.out_len_buffer[0];
		const bytes = this.copy_out(ptr, Number(len));
		this.symbols.tsv_free(ptr, len);
		const result = this.decoder.decode(bytes);
		if (status !== STATUS_OK) throw_payload_error(result);
		return result;
	}

	/**
	 * Drive one tape entry point (`tsv_parse_tape_<lang>`) at the goal and dialect the codes
	 * name and return the tape's words, throwing when the call reported an error.
	 *
	 * The payload is a word allocation of `ceil(len / 4)` words (`tsv_ffi`'s `words_to_ptr`),
	 * `len` the tape's byte length, so the whole allocation is copied — the tape plus its
	 * last word's padding, the `Uint32Array` an engine hands the facade — and freed by
	 * `tsv_free_tape` with the length the call wrote. The words are a view of the persistent
	 * result buffer, valid until the next call; the facade decodes them before it returns.
	 * An error's payload is the same `{"error": …}` JSON the other exports return, in a
	 * word allocation too.
	 */
	private call_ffi_tape(
		fn: FfiFn,
		source: string,
		source_type_code: number,
		dialect_code: number
	): Uint32Array {
		const ptr = this.invoke(fn, source, source_type_code, dialect_code);
		const m = this._marshal!;
		const status = m.out_status_buffer[0];
		const len = m.out_len_buffer[0];
		const byte_count = Number(len);
		const word_count = Math.ceil(byte_count / 4);
		const bytes = this.copy_out(ptr, word_count * 4);
		this.symbols.tsv_free_tape(ptr, len);
		if (status !== STATUS_OK) {
			throw_payload_error(this.decoder.decode(bytes.subarray(0, byte_count)));
		}
		return new Uint32Array(bytes.buffer, bytes.byteOffset, word_count);
	}

	/**
	 * Marshal `source` in, call `fn`, and check the call wrote its verdict — what every entry
	 * point shares. Returns the payload's pointer, its status and length left in the
	 * marshalling buffers for the caller to read (no result object: this runs inside every
	 * timed call), and the payload the caller's to copy out and free.
	 */
	private invoke(
		fn: FfiFn,
		source: string,
		source_type_code: number,
		dialect_code: number
	): NonNullable<Deno.PointerValue> {
		const m = this._marshal;
		if (!m) throw new Error('Native library not initialized');

		// Worst-case UTF-8 length is 3 bytes per UTF-16 code unit (astral chars
		// are 2 units → 4 bytes, still ≤ 3 per unit), so one capacity check
		// guarantees `encodeInto` consumes the whole source.
		const max_bytes = source.length * 3;
		if (max_bytes > m.source_buffer.length) {
			m.source_buffer = new Uint8Array(
				new ArrayBuffer(next_capacity(max_bytes, m.source_buffer.length))
			);
			m.source_ptr = Deno.UnsafePointer.of(m.source_buffer);
		}
		const { read, written } = this.encoder.encodeInto(source, m.source_buffer);
		if (read !== source.length) {
			throw new Error(`encodeInto consumed ${read} of ${source.length} source units`);
		}

		m.out_status_buffer[0] = STATUS_UNWRITTEN;
		const ptr = fn(
			m.source_ptr,
			written,
			source_type_code,
			dialect_code,
			m.out_len_ptr,
			m.out_status_ptr
		);

		if (ptr === null) {
			throw new Error('FFI function returned null pointer');
		}

		// The verdict BEFORE `out_len` is touched. One site per payload form writes both
		// (`tsv_ffi`'s `bytes_to_ptr` / `words_to_ptr`), so an unwritten status means an
		// unwritten length too — and the stale one left by the previous call would size a
		// `copyInto` past this allocation and hand the free function a length that isn't the
		// payload's, which is UB rather than a failed assertion. Leaking the pointer is the
		// right trade: a length this call did not write cannot be freed.
		if (m.out_status_buffer[0] === STATUS_UNWRITTEN) {
			throw new Error(
				`tsv left out_status unwritten — the call's verdict is unknowable, so this ` +
					`row's coverage would be fabricated. See lib/reject_probe.ts.`
			);
		}
		return ptr;
	}

	/**
	 * Copy `count` bytes at `ptr` into the persistent result buffer (grown first if it is too
	 * small) and return the view of them, at offset 0.
	 */
	private copy_out(ptr: NonNullable<Deno.PointerValue>, count: number): Uint8Array {
		const m = this._marshal!;
		if (count > m.result_buffer.length) {
			m.result_buffer = new Uint8Array(
				new ArrayBuffer(next_capacity(count, m.result_buffer.length))
			);
		}
		const bytes = m.result_buffer.subarray(0, count);
		new Deno.UnsafePointerView(ptr).copyInto(bytes);
		return bytes;
	}

	override dispose(): void {
		super.dispose();
		if (this._lib) {
			this._lib.close();
			this._lib = null;
		}
		this._marshal = null;
	}
}
