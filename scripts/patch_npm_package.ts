/**
 * Patches a wasm-pack `--target web` build into the published npm package shape.
 *
 * Creates:
 * - index.js — Node.js/Bun entry: auto-init via readFileSync + initSync (zero config) — in the
 *   parse-capable variants through `node_init.js`, which the `./parse` entry imports too
 * - browser.js — Browser/default entry: async `init()` with not-initialized
 *   guards — one around each engine function the facade calls, and a guarded
 *   SUBCLASS per class export, since a constructor cannot take a per-call guard
 *   and `new` before init would otherwise report the glue's opaque `TypeError`
 * - worker.js — the `./worker` subpath: browser.js under the name a worker
 *   consumer reaches for (the same module instance, so the same singleton)
 * - index.d.ts / browser.d.ts — type declarations, one per entry (the Node
 *   entry has one export the lazy entries don't: `wasm_module`)
 * - in the parse-capable variants, the `./parse` subpath — the parse family, its
 *   `parse_<lang>` decoding the engine's tape (`tape_engine.js`): `parse.js` (Node and Bun,
 *   initialized at import by `node_init.js`), `parse_browser.js` (the rest, behind the
 *   not-initialized guard of `lazy.js`, which holds the flag, `init` and `init_sync`
 *   `browser.js` re-exports), and `parse.d.ts`. The umbrella's root carries no parse code;
 *   the parse-only root re-exports the `./parse` entry whole. The format-only variant keeps
 *   its one-file entries.
 *
 * Also patches the generated glue itself (`tsv_wasm.js`): appends the
 * `reinstantiate` trap-recovery hook — only the glue can reach its module-level
 * `wasm` binding, which wasm-bindgen's `initSync` short-circuit otherwise makes
 * unrecoverable after a poisoning stack-overflow trap — and guards each class's
 * FinalizationRegistry so a stale handle GC'd after a reinstantiation leaks
 * instead of freeing an old pointer into the fresh instance. Every entry
 * re-exports the hook. It also makes the async init re-check `wasm` after its
 * load, so two overlapping inits keep one instance. See step 1b below.
 *
 * Also patches package.json (name, description, conditional exports, npm
 * metadata) and copies the variant README, the repo LICENSE and the third-party
 * `NOTICE` (`THIRD_PARTY_NOTICE`) into the package root. The crate has no `README.md` at its root — `README_format.md`,
 * `README_parse.md`, and `README_all.md` are the canonical sources and ship
 * as each package's `README.md`.
 *
 * The raw exports are flat — `parse_tape_<lang>(source, source_type?, dialect?)`,
 * `format_<lang>(…)` — and every entry publishes them through the hand-written facade
 * (`crates/tsv_wasm/npm/api.js` + `api_parse.js`, shared with the native `@fuzdev/tsv`), which owns
 * the `(source, options?)` bag, its errors, and the `{locations: true}` sugar. The function list is
 * extracted from the generated `tsv_wasm.js` (every `export function format_*` / `strip_*` /
 * `parse_imports_*`, and a `parse_<lang>` per raw `parse_tape_<lang>`, which the facade decodes),
 * so adding a language to `lang_bindings!` flows through the entries with no changes here. The
 * engine-only exports (`ENGINE_ONLY_PREFIXES`: the tape's `parse_tape_*`) are not published, and
 * the bench-only `parse_internal_*` (`tsv_wasm`'s `bench` feature) must not be compiled in at all.
 * Its TYPES do not flow through — the published declarations are the facade's hand-written
 * `facade_format.d.ts` / `facade_parse.d.ts`, so a new language also needs a declaration added
 * there. This script fails the build when one is missing (the declaration check alongside the
 * export validations), because the omission is otherwise silent all the way to a consumer. The
 * facade's option and error types are re-exported by the names those files declare
 * (`facade_type_names`).
 *
 * Every variant gets the facade's shared part (`api.js`: the options reader and the
 * format family; `facade_error.d.ts`, the `TsvError` shape and the `TsvParseError` every
 * family's results carry); the format-capable variants (`format`, `all`) the format
 * declarations (`facade_format.d.ts`); the parse-capable ones (`parse`, `all`) its
 * parse half — `api_parse.js` + `facade_parse.d.ts`, the tape route (`tape_engine.js` + the
 * generated `tape_decode.js`), the AST types they name (`tsv_ast.d.ts`), and the pure-JS
 * reconstruction helper (`locations.js` + `.d.ts`, over the internal `locations_core.js` the
 * decoder shares), whose functions it re-exports from the
 * `./parse` entries and `parse.d.ts` and exposes as the `./locations` subpath. The file table, that subpath's entry and the type names are
 * `scripts/npm_facade.ts`'s, shared with the napi staging. The format-only package loads
 * neither `api_parse.js` nor the helper.
 *
 * The `all` variant additionally ships the type strip — `strip_typescript`, the raw export
 * the `strip` cargo feature adds (no subset build enables it), published through the
 * facade's strip half (`api_strip.js` + `facade_strip.d.ts`) — the import records —
 * `parse_imports_typescript` / `parse_imports_svelte`, the raw exports the `imports` cargo
 * feature adds (no subset build enables it either), published through the facade's imports
 * half (`api_imports.js` + `facade_imports.d.ts`) — and the CLI:
 * `crates/tsv_wasm/npm/cli.js` is copied into the package root and wired up as the `tsv`
 * bin.
 *
 * Usage:  node scripts/roots/patch_npm_package.ts <format|parse|all>
 *
 *   format → crates/tsv_wasm/pkg/format/npm/ → @fuzdev/tsv-format-wasm
 *   parse  → crates/tsv_wasm/pkg/parse/npm/  → @fuzdev/tsv-parse-wasm
 *   all    → crates/tsv_wasm/pkg/all/npm/    → @fuzdev/tsv-wasm
 *
 * Reach: the checkout read-only, for the files the package copies and the facade's
 * declarations; writes beneath the variant's staging alone, the directory wasm-pack built;
 * and `gzip`, for the bundle's gzipped size (`PatchNpmPackageDeps`, built by
 * `scripts/roots/patch_npm_package.ts`).
 *
 * @module
 */

import type { FsDir, FsReadDir } from '@fuzdev/gro/fs.ts';

import type { WasmVariant } from '../benches/js/lib/tsv_artifacts.ts';
import {
	FACADE_SOURCE_DIR,
	LOCATIONS_EXPORT,
	type FacadeDeclarations,
	facade_files,
	facade_type_names
} from './npm_facade.ts';
import { NPM_SHARED_METADATA, THIRD_PARTY_NOTICE } from './npm_metadata.ts';
import { gzip_size, type GzipProgram } from './gzip_size.ts';
import { format_size } from './size.ts';
import { stage_file } from './stage_file.ts';
import { stage_file_between } from './stage_file_handle.ts';

const main_js = 'tsv_wasm.js';
const dts_file = 'tsv_wasm.d.ts';
/**
 * `dts_file` as an import specifier — what the generated `.d.ts` re-exports
 * from. Spelled with the **`.js`** extension, not extensionless and not
 * `.d.ts`: under `moduleResolution: node16`/`nodenext` a relative specifier in
 * a declaration file must carry the runtime extension (TS2834/TS2835), and TS
 * resolves `./x.js` to `./x.d.ts`. Extensionless works only for consumers on
 * the legacy resolver or with `skipLibCheck`, which is a coin flip we don't
 * need to take. Same rule for the two hand-written siblings below.
 */
const dts_module = `./${dts_file.replace(/\.d\.ts$/, '.js')}`;
const wasm_file = 'tsv_wasm_bg.wasm';
const cli_file = 'cli.js';
/** The `./worker` subpath — a re-export of `browser.js`, which is already the
 * no-auto-init entry a worker wants (`init_sync({module})` then call). Node and
 * Bun resolve the bare specifier to `index.js` via the `node` condition, so the
 * lazy entry is otherwise unreachable there; this gives it a name that says what
 * it is at the point of use, without a second copy of the wrappers. */
const worker_file = 'worker.js';
/** Declarations for the two lazy-init entries (`browser.js`, and `./worker`,
 * which re-exports it). Separate from `index.d.ts` only because the Node entry
 * has one extra export, `wasm_module`. */
const browser_dts = 'browser.d.ts';
// The hand-written facade every entry publishes through (`npm/api.js` +
// `api_parse.js`), shared with the native `@fuzdev/tsv`, and its declarations — named
// apart from those modules (`npm_facade.ts` says why). `api.js` (the options reader + the
// format family) rides every variant, the format declarations the format-capable ones, and
// the parse half the parse-capable ones, beside the helper it imports.
const api_file = 'api.js';
const format_dts = 'facade_format.d.ts';
const api_parse_file = 'api_parse.js';
// the parse family's tape route (`tape_engine.js`, over the generated `tape_decode.js`)
const tape_engine_file = 'tape_engine.js';
// the parse-capable variants' `./parse` entry (`parse.js` for Node and Bun, `parse_browser.js`
// elsewhere, one `parse.d.ts`) and the internal modules each condition's two entries share
const parse_file = 'parse.js';
const parse_browser_file = 'parse_browser.js';
const parse_dts_file = 'parse.d.ts';
const node_init_file = 'node_init.js';
const lazy_file = 'lazy.js';
const parse_dts = 'facade_parse.d.ts';
// the strip and imports halves, in the `all` variant alone
const api_strip_file = 'api_strip.js';
const strip_dts = 'facade_strip.d.ts';
const api_imports_file = 'api_imports.js';
const imports_dts = 'facade_imports.d.ts';
/**
 * The raw exports no published entry names: `parse_tape_*` (the binary parse wire, engine
 * plumbing the facade's `parse_<lang>` decodes). They ship in the raw glue; none is a facade
 * name. The bench-only `parse_internal_*` is not among them: a published build never compiles
 * it (`tsv_wasm`'s `bench` feature), and the patch refuses a glue that exports it.
 */
export const ENGINE_ONLY_PREFIXES: ReadonlyArray<string> = ['parse_tape_'];

/** A facade declaration file as an import specifier (`.js`, as `dts_module` explains). */
const dts_specifier = (file: string): string => file.replace(/\.d\.ts$/, '.js');

/** What `run_patch_npm_package` reaches. */
export interface PatchNpmPackageDeps {
	/** The checkout, read for the sources the package copies and the facade's declarations. */
	checkout: FsReadDir;
	/** Opens a variant's staging, `crates/tsv_wasm/pkg/<variant>/npm`, the one directory the
	 * patcher writes; wasm-pack made it, so it throws `FsError` when it's missing. */
	open_package: (variant: WasmVariant) => FsDir;
	/** `gzip`, for the bundle's gzipped size, `null` when it isn't on `PATH`. */
	gzip: GzipProgram | null;
	print: (line: string) => void;
	print_error: (line: string) => void;
}

/** `deps.gzip`, or the failure a missing one is. */
const require_gzip = (deps: PatchNpmPackageDeps): GzipProgram => {
	if (deps.gzip === null) throw new Error('gzip is not on PATH');
	return deps.gzip;
};

/**
 * The patch (module doc) of the variant `argv[0]` names.
 * @returns the exit code: `1` for a usage error or a generated bundle the patch refuses, else `0`
 * @throws when a file it reads is missing or a write fails
 */
export async function run_patch_npm_package(
	deps: PatchNpmPackageDeps,
	argv: ReadonlyArray<string>
): Promise<number> {
	const { print, print_error } = deps;
	/** A facade declaration file's exported type names, read from the checkout. */
	const declared_type_names = async (file: FacadeDeclarations): Promise<Array<string>> =>
		facade_type_names(file, await deps.checkout.read_text(`${FACADE_SOURCE_DIR}/${file}`));

	const variant = argv[0];
	if (variant !== 'format' && variant !== 'parse' && variant !== 'all') {
		print_error(`Usage: patch_npm_package.ts <format|parse|all>`);
		return 1;
	}

	const PKG_NAMES = {
		format: '@fuzdev/tsv-format-wasm',
		parse: '@fuzdev/tsv-parse-wasm',
		all: '@fuzdev/tsv-wasm'
	} as const;
	const pkg_name = PKG_NAMES[variant];
	const has_format_exports = variant !== 'parse';
	const has_parse_exports = variant !== 'format';
	const has_strip_exports = variant === 'all';
	const has_imports_exports = variant === 'all';
	// the staging, as printed; `pkg` is the handle every write goes through
	const pkg_root = `crates/tsv_wasm/pkg/${variant}/npm`;
	const pkg = deps.open_package(variant);
	const stage_deps = stage_file_between(deps.checkout, pkg);

	// The pure-JS line/column reconstruction helper (`npm/locations.js` + hand-written
	// `locations.d.ts`, over the internal `locations_core.js` the tape decoder builds
	// `{locations: true}`'s `loc` by too), which the `./parse` entries re-export. Rides the
	// parse-capable packages only — the format-only package has no use for it. Needs no WASM
	// init (pure computation over an already-parsed AST). A whole-module re-export (no init
	// guard), shared by parse.js + parse_browser.js and parse.d.ts (where `export *` carries
	// the helper's functions AND its types), so a new helper export reaches every entry, and
	// `@fuzdev/tsv`'s, with no list to keep.
	const locations_reexport = has_parse_exports ? `export * from './locations.js';\n` : '';

	// 1. Extract the public function exports from the generated JS.

	const generated_js = await pkg.read_text(main_js);
	const fns = [...generated_js.matchAll(/^export function (\w+)/gm)]
		.map((m) => m[1])
		.filter(
			(name) =>
				/^(format|parse|strip)_/.test(name) &&
				!ENGINE_ONLY_PREFIXES.some((prefix) => name.startsWith(prefix))
		)
		.sort();

	const expected_formats = ['format_css', 'format_svelte', 'format_typescript'];
	// `parse_imports_<lang>` is its own family: the `parse_` prefix would otherwise sweep it
	// into the parse family's checks and wiring
	const is_imports = (name: string): boolean => name.startsWith('parse_imports_');
	const has_format = fns.some((name) => name.startsWith('format_'));
	// the raw tape exports the `./parse` entries decode through — engine-only, so read off the
	// generated JS apart from the published names; each is a published `parse_<lang>`
	const tape_fns = [...generated_js.matchAll(/^export function (parse_tape_\w+)/gm)].map(
		(m) => m[1]!
	);
	const has_parse = tape_fns.length > 0;
	if (has_format_exports) {
		for (const name of expected_formats) {
			if (!fns.includes(name)) {
				print_error(`FAIL: generated ${main_js} is missing expected export \`${name}\``);
				return 1;
			}
		}
	} else if (has_format) {
		print_error(`FAIL: ${variant} variant contains format_* exports — stale build dir?`);
		return 1;
	}
	if (has_parse_exports && !has_parse) {
		print_error(
			`FAIL: ${variant} variant has no parse_tape_* exports — was \`--features parse\` passed?`
		);
		return 1;
	}
	if (!has_parse_exports && has_parse) {
		print_error(`FAIL: ${variant} variant contains parse_tape_* exports — stale build dir?`);
		return 1;
	}
	// the bench's `parse_internal_*` is no package's: a build that has it passed the bench
	// feature, which only the bench's own `deno` / `nodejs` builds do
	const bench_only = fns.filter((name) => name.startsWith('parse_internal_'));
	if (bench_only.length) {
		print_error(
			`FAIL: generated ${main_js} exports the bench-only ${bench_only.join(', ')} — ` +
				`built with \`--features bench\`?`
		);
		return 1;
	}
	// no raw export of the parse family is published: the facade's `parse_<lang>` decodes the
	// tape, and a raw `parse_*` beside it is an engine left behind
	const stray_parse = fns.filter((name) => name.startsWith('parse_') && !is_imports(name));
	if (stray_parse.length) {
		print_error(
			`FAIL: generated ${main_js} exports raw parse function(s) the facade does not publish ` +
				`(${stray_parse.join(', ')}) — stale build dir?`
		);
		return 1;
	}
	const has_strip = fns.some((name) => name.startsWith('strip_'));
	if (has_strip_exports && !fns.includes('strip_typescript')) {
		print_error(
			`FAIL: generated ${main_js} is missing expected export \`strip_typescript\` — was the ` +
				`default \`strip\` feature dropped?`
		);
		return 1;
	}
	if (!has_strip_exports && has_strip) {
		print_error(`FAIL: ${variant} variant contains strip_* exports — stale build dir?`);
		return 1;
	}
	const expected_imports = ['parse_imports_svelte', 'parse_imports_typescript'];
	const has_imports = fns.some(is_imports);
	if (has_imports_exports) {
		for (const name of expected_imports) {
			if (!fns.includes(name)) {
				print_error(
					`FAIL: generated ${main_js} is missing expected export \`${name}\` — was the ` +
						`default \`imports\` feature dropped?`
				);
				return 1;
			}
		}
	} else if (has_imports) {
		print_error(`FAIL: ${variant} variant contains parse_imports_* exports — stale build dir?`);
		return 1;
	}

	// wasm-bindgen emits exported structs as `export class` (e.g. IgnoreStack,
	// the discovery matcher). They re-export through the facade like functions;
	// the lazy entries wrap each in a guarded subclass so `new` before init reports
	// the same not-initialized error the function exports do (see step 3).
	const classes = [...generated_js.matchAll(/^export class (\w+)/gm)].map((m) => m[1]).sort();

	// 1b. Append the `reinstantiate` hook to the generated glue.
	//
	// A WASM stack overflow (a host stack too small for an input the depth limits accept) is
	// the one trap the instance does not survive: `__stack_pointer` is a plain
	// mutable global the trap never restores, so every later call on the instance
	// throws `memory access out of bounds` — and wasm-bindgen's `initSync`
	// short-circuits once initialized, so no public entry can recover. Only this
	// module can reach the glue's module-level `wasm` binding, which is why the
	// hook is patched in here rather than written beside the facade. It resets that
	// binding and re-runs `initSync` with the retained compiled module
	// (`wasmModule`, stored by `__wbg_finalize_init` on every init path), so
	// recovery is synchronous and pays one instantiation, never a recompile — and
	// because every glue export reads `wasm` at call time, existing bindings
	// (facade functions, a worker's wrappers) work against the fresh instance with
	// no rebind. The anchors below are asserted so a wasm-bindgen upgrade that
	// reshapes the glue fails this build loudly instead of shipping a hook that
	// silently misses.
	const glue_anchors = ['let wasmModule, wasmInstance, wasm;', 'function initSync(module)'];
	for (const anchor of glue_anchors) {
		if (!generated_js.includes(anchor)) {
			print_error(
				`FAIL: generated ${main_js} lacks the \`${anchor}\` anchor the reinstantiate hook ` +
					`patches against — did a wasm-bindgen upgrade reshape the glue?`
			);
			return 1;
		}
	}
	if (generated_js.includes('__tsv_instance_generation')) {
		print_error(
			`FAIL: generated ${main_js} is already patched with the reinstantiate hook — ` +
				`re-run the wasm-pack build before patching again`
		);
		return 1;
	}
	// Guard each exported class's lifecycle against a reinstantiation. Both free
	// paths — the FinalizationRegistry callback and explicit `free()` — go through
	// the LIVE `wasm` binding, so a handle minted against a discarded instance and
	// freed after a reinstantiation would free an old pointer into the NEW
	// instance: allocator corruption with no error at the point of cause. Each
	// handle is therefore stamped with the instance generation it was created
	// under (on the object for `free()`, in the registry's held value for the
	// callback — the generation must travel WITH the handle, since a module-level
	// "has any reinstantiation happened" check is a one-way fuse that would leak
	// every handle minted after the first recovery, fresh ones included). A stale
	// handle's free is a no-op that leaks the old object's bytes, which the
	// unreachable old instance leaks anyway; a current handle frees normally.
	const registry_pattern = /new FinalizationRegistry\(ptr => wasm\.(\w+)\(ptr, 1\)\)/g;
	const register_pattern = /(\w+)Finalization\.register\((\w+), \2\.__wbg_ptr, \2\)/g;
	const free_pattern =
		/free\(\) \{\n(\s+)const ptr = this\.__destroy_into_raw\(\);\n\s+wasm\.(\w+)\(ptr, 0\);\n/g;
	// Every exported METHOD too — not only the two free paths. A method hands
	// `this.__wbg_ptr` to the live `wasm` binding, so a handle from a discarded
	// instance would read the new instance's memory at an offset that meant
	// something else entirely: a wrong `is_ignored` verdict, or a fresh trap, with
	// nothing said at the point of cause. The receiver is routed through
	// `__tsv_live`, one generation compare per call, which throws on a stale handle
	// instead. Both call shapes wasm-bindgen emits are covered: the receiver first,
	// or after the return-slot pointer (`retptr`) of a method returning a string.
	const method_pattern = /(wasm\.\w+\((?:retptr, )?)this\.__wbg_ptr/g;
	// The async init's re-check. `__wbg_init` tests `wasm !== undefined` only BEFORE its
	// awaits, so an init that overlaps another — a second `init()`, or an `initSync` that
	// ran while the fetch/compile was pending — instantiates a second instance and, when it
	// finishes last, silently replaces `wasm` without bumping the instance generation: a
	// handle minted in between then reads the new instance's memory with no stale-handle
	// error. Re-testing after the load keeps whichever instance initialized first, so the
	// late instance is simply dropped (it was never finalized, so nothing references it).
	const init_load_pattern = /^([ \t]*)(const \{ instance, module \} = await __wbg_load\(.*\);)$/gm;
	let init_load_rewrites = 0;
	let registry_rewrites = 0;
	let free_rewrites = 0;
	let method_rewrites = 0;
	/** Register sites per class — the constructor's, plus `__wrap`'s if Rust ever
	 * hands one back. The count is read twice below: as a rewrite tally, and as the
	 * `__wrap` tripwire the lazy entries' guarded subclass needs. */
	const register_sites = new Map<string, number>();
	const patched_glue =
		generated_js
			.replace(registry_pattern, (_m, free_fn) => {
				registry_rewrites++;
				return (
					`new FinalizationRegistry(({ ptr, gen }) => {\n` +
					`    // patched by patch_npm_package.ts: a pointer stamped with an older\n` +
					`    // instance generation belongs to a discarded instance - freeing it into\n` +
					`    // the current one would corrupt its allocator, so leak it instead\n` +
					`    if (gen === __tsv_instance_generation) wasm.${free_fn}(ptr, 1);\n` +
					`})`
				);
			})
			.replace(register_pattern, (_m, cls, obj) => {
				register_sites.set(cls, (register_sites.get(cls) ?? 0) + 1);
				return (
					`${cls}Finalization.register(${obj}, ` +
					`{ ptr: ${obj}.__wbg_ptr, gen: (${obj}.__tsv_gen = __tsv_instance_generation) }, ${obj})`
				);
			})
			.replace(free_pattern, (_m, indent, free_fn) => {
				free_rewrites++;
				return (
					`free() {\n` +
					`${indent}const ptr = this.__destroy_into_raw();\n` +
					`${indent}// patched by patch_npm_package.ts: a handle from a discarded instance is\n` +
					`${indent}// already gone - freeing its pointer into the live one would corrupt the\n` +
					`${indent}// allocator, so this is a no-op for it\n` +
					`${indent}if (this.__tsv_gen === __tsv_instance_generation) wasm.${free_fn}(ptr, 0);\n`
				);
			})
			.replace(method_pattern, (_m, call) => {
				method_rewrites++;
				return `${call}__tsv_live(this).__wbg_ptr`;
			})
			.replace(init_load_pattern, (_m, indent, load) => {
				init_load_rewrites++;
				return (
					`${indent}${load}\n` +
					`${indent}// patched by patch_npm_package.ts: an overlapping init (a second init, or\n` +
					`${indent}// an initSync during the await) may have initialized the module meanwhile;\n` +
					`${indent}// keep that instance, since replacing it would orphan every handle minted\n` +
					`${indent}// against it\n` +
					`${indent}if (wasm !== undefined) return wasm;`
				);
			}) +
		`
// ---- appended by patch_npm_package.ts ----

let __tsv_instance_generation = 0;

/**
 * The receiver of every exported method, checked against the instance it was
 * minted under: a handle that outlived a \`reinstantiate()\` points into a
 * discarded linear memory, and calling into the live one with it would read
 * unrelated bytes as the object. Throws instead. (\`free()\` on such a handle is
 * a no-op rather than a throw - a finalizer or a cleanup path must not fail.)
 */
function __tsv_live(handle) {
    if (handle.__tsv_gen !== __tsv_instance_generation) {
        throw new Error(
            'this handle belongs to a WASM instance that reinstantiate() discarded \\u2014 rebuild it'
        );
    }
    return handle;
}

/**
 * Discard the current WASM instance and synchronously initialize a fresh one
 * from the already-compiled module - the recovery for a poisoning trap (a stack
 * overflow leaves \`__stack_pointer\` where the deep call left it, so every later
 * call throws \`memory access out of bounds\`). Reuses the compiled
 * \`WebAssembly.Module\`, so this never recompiles. Throws if the module was
 * never initialized. Objects backed by the old instance (e.g. \`IgnoreStack\`)
 * are invalidated - rebuild them after: every method on a stale one throws, and
 * \`free()\` on it is a safe no-op.
 */
export function reinstantiate() {
    if (wasm === undefined) {
        throw new Error('cannot reinstantiate: the WASM module was never initialized');
    }
    const module = wasmModule;
    wasm = undefined;
    __tsv_instance_generation += 1;
    initSync({ module });
}
`;
	// The async init has exactly one load site, and it must be re-checked: a reshaped
	// `__wbg_init` would otherwise reopen the overlapping-init race in silence.
	if (init_load_rewrites !== 1) {
		print_error(
			`FAIL: found ${init_load_rewrites} \`const { instance, module } = await __wbg_load(…);\` ` +
				`site(s) in ${main_js}, expected exactly one (in \`__wbg_init\`) — the async init drifted ` +
				`from the shape the overlapping-init re-check patches`
		);
		return 1;
	}
	// Every method site must be routed, and none may remain: a receiver handed to
	// `wasm` any other way is a stale-handle path the guard does not cover.
	if (classes.length > 0 && method_rewrites === 0) {
		print_error(
			`FAIL: found ${classes.length} exported class(es) in ${main_js} but no method site handing ` +
				`\`this.__wbg_ptr\` to \`wasm\` — the method shape drifted from the pattern the ` +
				`stale-handle guard rewrites`
		);
		return 1;
	}
	if (/wasm\.\w+\([^)]*\bthis\.__wbg_ptr/.test(patched_glue)) {
		print_error(
			`FAIL: a method in ${main_js} still hands \`this.__wbg_ptr\` to \`wasm\` unguarded — a ` +
				`call shape the stale-handle guard does not recognize`
		);
		return 1;
	}
	// The complement, which neither check above can see because it names no `wasm` call:
	// every raw receiver left in the glue must be a shape that never hands a pointer to
	// the live instance — `__destroy_into_raw`'s read-and-zero, the constructor's
	// assignment, its (rewritten) registration — and only `free()` may call
	// `__destroy_into_raw()`. The read is counted rather than exempted outright: the same
	// `const ptr = this.__wbg_ptr;` line in a method is exactly the aliasing to catch, as
	// is a `self`-consuming method (whose glue destroys the handle and passes the pointer
	// on) — stale-handle paths the rewrite would otherwise miss in silence.
	const raw_receivers = patched_glue
		.split('\n')
		.filter((line) => /\bthis\.__wbg_ptr\b/.test(line))
		.filter(
			(line) =>
				!/^\s*const ptr = this\.__wbg_ptr;$/.test(line) &&
				!/^\s*this\.__wbg_ptr = (?:0|ret(?: >>> 0)?);$/.test(line) &&
				!/Finalization\.register\(this, \{ ptr: this\.__wbg_ptr, gen: /.test(line)
		);
	const ptr_reads = patched_glue.match(/^\s*const ptr = this\.__wbg_ptr;$/gm)?.length ?? 0;
	const destroy_calls = patched_glue.match(/\bthis\.__destroy_into_raw\(\)/g)?.length ?? 0;
	if (
		raw_receivers.length > 0 ||
		ptr_reads !== classes.length ||
		destroy_calls !== classes.length
	) {
		print_error(
			`FAIL: ${main_js} reads a receiver the stale-handle guard does not cover — ` +
				`${raw_receivers.length} unrecognized \`this.__wbg_ptr\` line(s)` +
				raw_receivers.map((line) => `\n  ${line.trim()}`).join('') +
				`\n${ptr_reads} \`const ptr = this.__wbg_ptr;\` read(s) and ${destroy_calls} ` +
				`\`this.__destroy_into_raw()\` call(s) for ${classes.length} class(es), where each ` +
				`class's \`__destroy_into_raw\` makes exactly one read and its \`free()\` one call`
		);
		return 1;
	}
	if (registry_rewrites !== classes.length || free_rewrites !== classes.length) {
		print_error(
			`FAIL: rewrote ${registry_rewrites} FinalizationRegistry callback(s) and ${free_rewrites} ` +
				`free() method(s) in ${main_js} but found ${classes.length} exported class(es) — the ` +
				`class shape drifted from the pattern the reinstantiate guard rewrites`
		);
		return 1;
	}
	// A class registers at least once (its constructor); a class that is also
	// returned from Rust registers again in its `__wrap`.
	const register_rewrites = [...register_sites.values()].reduce((sum, n) => sum + n, 0);
	if (register_rewrites < classes.length) {
		print_error(
			`FAIL: rewrote ${register_rewrites} FinalizationRegistry.register site(s) in ${main_js} but ` +
				`found ${classes.length} exported class(es) — the register shape drifted from the ` +
				`pattern the reinstantiate guard stamps`
		);
		return 1;
	}
	// The `__wrap` tripwire for the lazy entries' guarded subclass (step 3). A class
	// RETURNED from Rust is wrapped by the glue's own `X.__wrap`, which builds the
	// BASE prototype — so such an instance would fail `instanceof` against the name
	// `browser.js` and `./worker` export, silently, in browsers only. No class is
	// returned today; this fails the build the day one is, rather than letting the
	// subclass quietly become wrong.
	const wrapped_classes = classes.filter((name) => (register_sites.get(name) ?? 0) > 1);
	if (wrapped_classes.length) {
		print_error(
			`FAIL: class(es) ${wrapped_classes.join(', ')} are RETURNED from Rust (a second ` +
				`FinalizationRegistry.register site, in \`__wrap\`). The lazy entries wrap each class in a ` +
				`guarded subclass, and \`__wrap\` builds the base prototype — so an instance handed back ` +
				`from Rust would not be \`instanceof\` the class browser.js/worker.js exports. Decide how ` +
				`those entries should present this class before shipping it.`
		);
		return 1;
	}
	await pkg.write(main_js, patched_glue);
	print(`Patched ${pkg_root}/${main_js}: reinstantiate hook`);

	// IgnoreStack is format-gated, so it rides the format and all variants only.
	if (has_format_exports) {
		if (!classes.includes('IgnoreStack')) {
			print_error(`FAIL: generated ${main_js} is missing expected export \`IgnoreStack\``);
			return 1;
		}
	} else if (classes.length) {
		print_error(
			`FAIL: ${variant} variant contains class exports (${classes.join(', ')}) — stale build dir?`
		);
		return 1;
	}
	print(`Exports: ${[...fns, ...classes].join(', ')}`);

	// The facade's families, keyed by language — read off the raw export names, so a new
	// `lang_bindings!` language reaches the entries with no edit here.
	const languages_of = (pattern: RegExp): Array<string> =>
		fns.map((name) => pattern.exec(name)?.[1]).filter((l): l is string => l !== undefined);
	const format_languages = languages_of(/^format_(\w+)$/);
	const parse_languages = tape_fns.map((name) => name.slice('parse_tape_'.length)).sort();
	/** The names the facade publishes per family — the raw names, which it keeps, and the
	 * parse family's `parse_<lang>` over each raw tape export. */
	const format_fns = fns.filter((name) => name.startsWith('format_'));
	const parse_fns = parse_languages.map((language) => `parse_${language}`);
	const strip_fns = fns.filter((name) => name.startsWith('strip_'));
	const strip_languages = languages_of(/^strip_(\w+)$/);
	const imports_fns = fns.filter(is_imports);
	const imports_languages = languages_of(/^parse_imports_(\w+)$/);

	// The types the variant's facade declares — each family's option bags and result types, and
	// the `TsvError` / `TsvParseError` every family's result carries — re-exported by NAME, so the
	// tsv_ast/locations star exports can never ambiguate them away (the TS2308 rule). The
	// format bags ride the format-capable variants alone, as their declaration file does.
	const api_types = has_format_exports ? await declared_type_names(format_dts) : [];
	const error_types = await declared_type_names('facade_error.d.ts');
	const api_parse_types = has_parse_exports ? await declared_type_names(parse_dts) : [];
	const api_strip_types = has_strip_exports ? await declared_type_names(strip_dts) : [];
	const api_imports_types = has_imports_exports ? await declared_type_names(imports_dts) : [];

	// Every function and class the entries' `.d.ts` will re-export must actually be
	// DECLARED where it is re-exported from: the facade's functions in its hand-written
	// `facade_format.d.ts` / `facade_parse.d.ts`, the classes in the generated `tsv_wasm.d.ts` (the types
	// above are read off those declarations, so they cannot drift). Not a
	// formality: nothing ties a hand-written declaration to the export it types, and a
	// name that drifts out does NOT fail loudly downstream — without `skipLibCheck` it is
	// a TS2614 *inside the shipped package*, and WITH it (the common consumer config)
	// the export silently degrades to `any`, so the package keeps type-checking while
	// checking nothing. `npm run typecheck:packages` grades the merged `.d.ts` as a
	// consumer compiles it, but only at release (publish.ts Step 6) or on demand; this is
	// the one place the drift fails the build itself. Checked here, with the other export validations,
	// so a failure leaves no half-patched package behind.
	const generated_dts = await pkg.read_text(dts_file);
	const format_dts_source = await deps.checkout.read_text(`${FACADE_SOURCE_DIR}/${format_dts}`);
	const parse_dts_source = await deps.checkout.read_text(`${FACADE_SOURCE_DIR}/${parse_dts}`);
	const strip_dts_source = await deps.checkout.read_text(`${FACADE_SOURCE_DIR}/${strip_dts}`);
	const imports_dts_source = await deps.checkout.read_text(`${FACADE_SOURCE_DIR}/${imports_dts}`);
	const undeclared = [
		...format_fns.map((name) => [format_dts, format_dts_source, 'declare function', name] as const),
		...parse_fns.map((name) => [parse_dts, parse_dts_source, 'declare function', name] as const),
		...strip_fns.map((name) => [strip_dts, strip_dts_source, 'declare function', name] as const),
		...imports_fns.map(
			(name) => [imports_dts, imports_dts_source, 'declare function', name] as const
		),
		...classes.map((name) => [dts_file, generated_dts, 'class', name] as const)
	].filter(([, source, kind, name]) => !new RegExp(`^export ${kind} ${name}\\b`, 'm').test(source));
	if (undeclared.length) {
		print_error(
			`FAIL: missing declarations — ${undeclared.map(([file, , kind, name]) => `${kind} \`${name}\` in ${file}`).join(', ')}. ` +
				`index.d.ts re-exports the name${undeclared.length === 1 ? '' : 's'} anyway, which ships ` +
				`untyped under a consumer's skipLibCheck. Declare facade functions in ` +
				`${FACADE_SOURCE_DIR}/${format_dts} / ${parse_dts} / ${strip_dts} / ${imports_dts}; a class comes from the generated ${dts_file}.`
		);
		return 1;
	}

	// The facade wiring both entries share: the engine families handed to `create_*_api`
	// (each raw export under its alias `_<name>`, optionally wrapped), then the published
	// names destructured out of the result.
	const engine_table = (languages: Array<string>, raw: (language: string) => string): string =>
		`{ ${languages.map((language) => `${language}: ${raw(language)}`).join(', ')} }`;
	// each factory is imported only where an export uses it — a parse-only entry has no
	// format functions, though its `api_parse.js` still imports `api.js`'s shared helpers
	const facade_imports =
		(format_fns.length ? `import { create_format_api } from './${api_file}';\n` : '') +
		(strip_fns.length ? `import { create_strip_api } from './${api_strip_file}';\n` : '') +
		(imports_fns.length ? `import { create_imports_api } from './${api_imports_file}';\n` : '');
	const facade_exports = (wrap: (raw: string) => string): string =>
		(format_fns.length
			? `export const { ${format_fns.join(', ')} } = create_format_api({\n` +
				format_languages.map((l) => `\t${l}: ${wrap(`_format_${l}`)}`).join(',\n') +
				`\n});\n`
			: '') +
		(strip_fns.length
			? `export const { ${strip_fns.join(', ')} } = create_strip_api(` +
				`${engine_table(strip_languages, (l) => wrap(`_strip_${l}`))});\n`
			: '') +
		(imports_fns.length
			? `export const { ${imports_fns.join(', ')} } = create_imports_api(` +
				`${engine_table(imports_languages, (l) => wrap(`_parse_imports_${l}`))});\n`
			: '');

	// 2'. The parse-capable variants split the parse family onto its own `./parse` entry,
	// whose static graph holds the tape decoder (`tape_engine.js` → `tape_decode.js`), so a
	// root import that never parses never loads it. The root keeps format, the strip, the
	// import records and the classes (`@fuzdev/tsv-wasm`), or re-exports the `./parse` entry
	// whole (`@fuzdev/tsv-parse-wasm`, whose purpose is to parse — `./parse` is then an alias
	// a consumer can swap package names under). Two internal modules carry what the entries
	// of one condition share, so a process importing both initializes one instance:
	// `node_init.js` compiles and initializes at import (the root and `parse.js` import it),
	// and `lazy.js` holds the browser entries' ready flag, `init` and `init_sync` (the root and
	// `parse_browser.js` import it). The format-only variant keeps the one-file entries below,
	// unchanged.
	const root_fns = fns.filter((name) => !parse_fns.includes(name));
	const parse_reexport = variant === 'parse' ? `export * from './parse.js';\n` : '';
	const parse_browser_reexport = variant === 'parse' ? `export * from './parse_browser.js';\n` : '';
	const parse_raw = parse_languages.map((l) => `parse_tape_${l}`);
	const parse_facade = (wrap: (raw: string) => string): string =>
		`export const { ${parse_fns.join(', ')} } = create_parse_api({\n` +
		`\tparse: create_tape_parse(${engine_table(parse_languages, (l) => wrap(`_parse_tape_${l}`))})\n});\n`;
	const parse_imports =
		`import {\n${parse_raw.map((f) => `\t${f} as _${f},`).join('\n')}\n} from './${main_js}';\n` +
		`import { create_parse_api } from './${api_parse_file}';\n` +
		`import { create_tape_parse } from './${tape_engine_file}';\n`;
	const split_index_js = `import {
	reinstantiate${[...root_fns.map((f) => `,\n\t${f} as _${f}`), ...classes.map((c) => `,\n\t${c}`)].join('')}
} from './${main_js}';
${facade_imports}
// the compiled module and the lifecycle pair, initialized at import by \`${node_init_file}\` - the
// module the \`./parse\` entry imports too, so the two share one instance
export { init, init_sync, wasm_module } from './${node_init_file}';
${
	root_fns.length
		? `\n// the published functions: the shared facade over the raw flat exports\n${facade_exports((raw) => raw)}`
		: ''
}
export { reinstantiate${classes.map((c) => `, ${c}`).join('')} };
${parse_reexport}`;
	const node_init_js = `import { readFileSync } from 'node:fs';
import { default as _init, initSync } from './${main_js}';

/** The compiled WASM module backing this package's exports. Pass it to a worker
 * (\`workerData\`/\`postMessage\`) and initialize there via \`${pkg_name}/worker\`'s
 * \`init_sync({module})\` - no worker recompiles, and compiled code is shared. */
export const wasm_module = new WebAssembly.Module(
	readFileSync(new URL('./${wasm_file}', import.meta.url))
);
initSync({ module: wasm_module });

// The lifecycle pair the lazy entries export too - already initialized above, so both
// are no-ops here. Declared rather than re-exported under an alias, so each carries its
// export name (the glue's own are \`__wbg_init\` and \`initSync\`).
/** Initialize the WASM module - done at import on this entry, so a no-op. */
export async function init(...args) {
	await _init(...args);
}
/** Synchronously initialize the WASM module - done at import on this entry, so a no-op. */
export function init_sync(...args) {
	initSync(...args);
}
`;
	// The lifecycle the root exports, on the `./parse` entry too — the same bindings, re-exported
	// from the module that owns them — so a parse-only consumer initializes (and recovers) through
	// the path it parses from. `wasm_module` stays the Node root's: `parse.d.ts` serves both
	// conditions, and the browser one compiles nothing to export.
	const parse_lifecycle = (init_module: string): string =>
		`// the lifecycle the root exports too, the same bindings, so a parse-only consumer imports\n` +
		`// \`init\` / \`init_sync\` / \`reinstantiate\` from the path it parses from\n` +
		`export { init, init_sync } from './${init_module}';\n` +
		`export { reinstantiate } from './${main_js}';\n`;
	const parse_js = `// The \`${pkg_name}/parse\` entry under Node and Bun: the parse family, \`parse_<lang>\` decoding
// the engine's tape. Importing it compiles and initializes the module (\`${node_init_file}\`,
// the instance the root entry shares).
import './${node_init_file}';
${parse_imports}
${parse_facade((raw) => raw)}${locations_reexport}${parse_lifecycle(node_init_file)}`;
	const parse_browser_js = `// The \`${pkg_name}/parse\` entry everywhere but Node and Bun: the parse family behind the
// not-initialized guard the root's \`init()\` lifts (\`${lazy_file}\`, the flag both share).
${parse_imports}import { _guarded } from './${lazy_file}';

${parse_facade((raw) => `_guarded(${raw})`)}${locations_reexport}${parse_lifecycle(lazy_file)}`;
	/** The modules the split adds beside the two root entries. */
	const split_modules: Array<[string, string]> = [];

	// 2. Create index.js — Node.js/Bun entry: auto-init via readFileSync + initSync.
	// WASM is initialized synchronously at import time, so no init guard needed.
	// The module is compiled here rather than left to `initSync` (which would
	// compile the same bytes internally) so the compiled `WebAssembly.Module` can be
	// exported: it is the one piece a worker-pool consumer cannot obtain otherwise,
	// since the `.wasm` file is not an exports entry. Handing it to a worker that
	// initializes via the `./worker` subpath means no worker recompiles — V8 shares
	// compiled wasm code across isolates, so tier-up is paid once process-wide.

	const index_js = `import { readFileSync } from 'node:fs';
import {
	default as _init,
	initSync,
	reinstantiate,
${[...fns.map((f) => `\t${f} as _${f},`), ...classes.map((c) => `\t${c},`)].join('\n')}
} from './${main_js}';
${facade_imports}
/** The compiled WASM module backing this package's exports. Pass it to a worker
 * (\`workerData\`/\`postMessage\`) and initialize there via \`${pkg_name}/worker\`'s
 * \`init_sync({module})\` - no worker recompiles, and compiled code is shared. */
const wasm_module = new WebAssembly.Module(
	readFileSync(new URL('./${wasm_file}', import.meta.url))
);
initSync({ module: wasm_module });

// The lifecycle pair the lazy entries export too - already initialized above, so both
// are no-ops here. Declared rather than re-exported under an alias, so each carries its
// export name (the glue's own are \`__wbg_init\` and \`initSync\`).
/** Initialize the WASM module - done at import on this entry, so a no-op. */
export async function init(...args) {
	await _init(...args);
}
/** Synchronously initialize the WASM module - done at import on this entry, so a no-op. */
export function init_sync(...args) {
	initSync(...args);
}

// the published functions: the shared facade over the raw flat exports
${facade_exports((raw) => raw)}
export { reinstantiate, wasm_module${classes.map((c) => `, ${c}`).join('')} };
${locations_reexport}`;

	await pkg.write('index.js', has_parse_exports ? split_index_js : index_js);
	print(`Created ${pkg_root}/index.js`);

	/** The `init` doc's lines, shared by the lazy init and both `.d.ts`: what it is required for
	 * (an engine call, the `./parse` entry's too), and what needs no init — the facade's argument
	 * checks always, and the pure-JS reconstruction helper where the variant ships it. */
	const init_doc_lines = has_parse_exports
		? [
				'Initialize the WASM module. Required in browsers before any engine call, the `./parse`',
				"entry's included (it shares this initialization); the pure-JS reconstruction helper and",
				'the option and source checks need none. No-op if already initialized; overlapping calls',
				'share one initialization.'
			]
		: [
				'Initialize the WASM module. Required in browsers before any engine call; the option',
				'and source checks need none. No-op if already initialized; overlapping calls share one',
				'initialization.'
			];
	/** `init_doc_lines` as a doc comment. */
	const init_doc = `/**\n${init_doc_lines.map((line) => ` * ${line}\n`).join('')} */`;

	// 3. Create browser.js — Browser/default entry: async init() with guards.
	// Vite and other bundlers pick this via the "default" export condition and handle
	// the `new URL('./tsv_wasm_bg.wasm', import.meta.url)` pattern natively.

	const browser_js = `import {
	default as _init,
	initSync,
${[...fns, ...classes].map((f) => `\t${f} as _${f},`).join('\n')}
} from './${main_js}';
${facade_imports}// the trap-recovery hook re-exports as-is - it guards itself (throws until initialized)
export { reinstantiate } from './${main_js}';
${
	// the reconstruction helper is pure JS — re-export directly, no init guard
	locations_reexport
}
let _ready = false;
/** The in-flight async init, shared by every overlapping \`init()\` so they compile and
 * instantiate once; cleared on failure so a later call can retry. */
let _init_p;

function _check() {
	if (!_ready) throw new Error('${pkg_name}: WASM not initialized. Call \\\`await init()\\\` first.');
}

/** One engine function behind the not-initialized guard. The facade validates the
 * options bag before it calls in here, so a bad bag reports itself even before
 * \`init()\`; a well-formed call before it gets this guard's message. */
const _guarded =
	(f) =>
	(...args) => {
		_check();
		return f(...args);
	};

${init_doc}
export async function init(...args) {
	if (_ready) return;
	await (_init_p ??= _init(...args).then(
		() => {
			_ready = true;
		},
		(error) => {
			_init_p = undefined;
			// an init_sync() that landed while this one was pending already initialized
			if (_ready) return;
			throw error;
		}
	));
}

/** Synchronously initialize the WASM module. Works in Workers (not Chrome main thread for >4KB WASM). */
export function init_sync(...args) {
	if (_ready) return;
	initSync(...args);
	_ready = true;
}

${classes
	.map(
		// A guarded SUBCLASS, not a re-export: constructing before init reaches the
		// glue's `wasm.<ctor>()` with `wasm` still undefined, which throws an opaque
		// `TypeError: Cannot read properties of undefined` — the one export family in
		// this entry that answered the not-initialized case differently from every
		// other. Subclassing keeps everything else the base class's: `instanceof`, the
		// prototype methods, `free()`, and the FinalizationRegistry stamping its
		// constructor does. The guard runs before `super()`, which is legal precisely
		// because it does not touch `this`.
		(c) =>
			`export class ${c} extends _${c} {
	constructor(...args) {
		_check();
		super(...args);
	}
}`
	)
	.join(
		'\n\n'
	)}${classes.length ? '\n\n' : ''}// the published functions: the shared facade over the guarded raw exports
${facade_exports((raw) => `_guarded(${raw})`)}`;

	// The split variants' browser pair: the ready flag, `init` and `init_sync` in `lazy.js`, which
	// `browser.js` re-exports and `parse_browser.js` guards with — one flag, so one `init()` serves
	// both entries.
	const lazy_js = `import { default as _init, initSync } from './${main_js}';

let _ready = false;
/** The in-flight async init, shared by every overlapping \`init()\` so they compile and
 * instantiate once; cleared on failure so a later call can retry. */
let _init_p;

/** Throws until the module is initialized. */
export function _check() {
	if (!_ready) throw new Error('${pkg_name}: WASM not initialized. Call \\\`await init()\\\` first.');
}

/** One engine function behind the not-initialized guard. The facade validates the
 * options bag before it calls in here, so a bad bag reports itself even before
 * \`init()\`; a well-formed call before it gets this guard's message. */
export const _guarded =
	(f) =>
	(...args) => {
		_check();
		return f(...args);
	};

${init_doc}
export async function init(...args) {
	if (_ready) return;
	await (_init_p ??= _init(...args).then(
		() => {
			_ready = true;
		},
		(error) => {
			_init_p = undefined;
			// an init_sync() that landed while this one was pending already initialized
			if (_ready) return;
			throw error;
		}
	));
}

/** Synchronously initialize the WASM module. Works in Workers (not Chrome main thread for >4KB WASM). */
export function init_sync(...args) {
	if (_ready) return;
	initSync(...args);
	_ready = true;
}
`;
	const split_root_imports = [...root_fns, ...classes].map((f) => `\t${f} as _${f},`).join('\n');
	const split_browser_js = `${
		split_root_imports ? `import {\n${split_root_imports}\n} from './${main_js}';\n` : ''
	}${facade_imports}${
		classes.length || root_fns.length
			? `import { ${[...(classes.length ? ['_check'] : []), ...(root_fns.length ? ['_guarded'] : [])].join(', ')} } from './${lazy_file}';\n`
			: ''
	}
// the trap-recovery hook re-exports as-is - it guards itself (throws until initialized)
export { reinstantiate } from './${main_js}';
// the lifecycle pair, whose ready flag the \`./parse\` entry's guard reads too
export { init, init_sync } from './${lazy_file}';

${classes
	.map(
		(c) =>
			`export class ${c} extends _${c} {
	constructor(...args) {
		_check();
		super(...args);
	}
}`
	)
	.join('\n\n')}${classes.length ? '\n\n' : ''}${
		root_fns.length
			? `// the published functions: the shared facade over the guarded raw exports\n${facade_exports((raw) => `_guarded(${raw})`)}`
			: ''
	}${parse_browser_reexport}`;
	split_modules.push(
		[node_init_file, node_init_js],
		[lazy_file, lazy_js],
		[parse_file, parse_js],
		[parse_browser_file, parse_browser_js]
	);

	await pkg.write('browser.js', has_parse_exports ? split_browser_js : browser_js);
	print(`Created ${pkg_root}/browser.js`);

	// 3a. The parse-capable variants' other modules: the `./parse` entry's two conditions
	// (`parse.js` for Node and Bun, `parse_browser.js` for the rest), and the internal init
	// modules each pair of entries shares.
	if (has_parse_exports) {
		for (const [file, text] of split_modules) {
			await pkg.write(file, text);
			print(`Created ${pkg_root}/${file}`);
		}
	}

	// 3b. Create worker.js — the `./worker` subpath, a re-export of browser.js.
	// `export *` keeps it the SAME module instance, so `init_sync` here initializes
	// the singleton every other import of it sees. A copy of the wrappers would not.

	const worker_js = `// The \`${pkg_name}/worker\` entry: the same lazy-init exports as the browser
// entry, under the name a worker reaches for. Initialize once per worker with
// \`init_sync({module})\`, passing the \`wasm_module\` the main thread exports from
// \`${pkg_name}\` - that shares compiled code across isolates instead of
// recompiling per worker. In a browser Web Worker, \`await init()\` works too.
export * from './browser.js';
`;

	await pkg.write(worker_file, worker_js);
	print(`Created ${pkg_root}/${worker_file}`);

	// 4. Create the type declarations — one file per entry.
	// The facade's functions and option types re-export by name from its hand-written
	// declarations, the classes from the generated ones; init/init_sync are declared with
	// clean signatures to avoid leaking wasm-bindgen internals (InitOutput with raw
	// pointers).

	// wasm-bindgen declares each class's `[Symbol.dispose]()`, which names a symbol only
	// the `esnext.disposable` lib declares: a consumer on a plain `es2022` lib without
	// `skipLibCheck` gets TS2550 from inside the package. A triple-slash lib reference pulls
	// that one lib in for whoever loads the declaration, whatever their own `lib` says —
	// written only where the generated file needs it (the classes ride the format-capable
	// variants).
	const dispose_lib_reference = '/// <reference lib="esnext.disposable" />\n';
	if (
		generated_dts.includes('[Symbol.dispose]') &&
		!generated_dts.startsWith(dispose_lib_reference)
	) {
		await pkg.write(dts_file, dispose_lib_reference + generated_dts);
		print(`Patched ${pkg_root}/${dts_file}: esnext.disposable lib reference`);
	}

	const named_reexport = (names: Array<string>, from: string, type_only: boolean): string =>
		names.length
			? `export ${type_only ? 'type ' : ''}{ ${names.join(', ')} } from './${from}';\n`
			: '';
	// The lifecycle every entry declares — the root's, the browser and `./worker` entries', and the
	// `./parse` entry's, whose two conditions re-export the root's bindings. `wasm_module` is not
	// part of it (only the Node root compiles one; see `index_dts`).
	const lifecycle_dts = `${init_doc}
export declare function init(module_or_path?: {
	module_or_path: RequestInfo | URL | Response | BufferSource | WebAssembly.Module;
}): Promise<void>;
/** Synchronously initialize the WASM module. Works in Node.js and Workers (not Chrome main thread for >4KB WASM). */
export declare function init_sync(module: {
	module: BufferSource | WebAssembly.Module;
}): void;
/**
 * Discard the current WASM instance and synchronously initialize a fresh one
 * from the already-compiled module — the recovery for a poisoning trap: a stack
 * overflow (a host stack too small for an input the depth limits accept)
 * leaves the instance throwing \`memory access out of bounds\` on every later
 * call, and \`init_sync\` short-circuits once initialized. Never recompiles
 * (the compiled \`WebAssembly.Module\` is retained); synchronous, so the same
 * environment constraints as \`init_sync\` apply. Throws if the module was never
 * initialized.${
		classes.length
			? ` Objects backed by the old instance (e.g. \`${classes[0]}\`) are
 * invalidated — rebuild them after: every method on a stale one throws, and
 * \`free()\` on it is a safe no-op.`
			: ''
	}
 */
export declare function reinstantiate(): void;
`;
	// the `./parse` entry's declarations: the parse family, its AST, option and result types,
	// the reconstruction helper, and the error types a failed result carries — on that entry
	// alone (the `@fuzdev/tsv-parse-wasm` root re-exports it whole) — and the lifecycle
	const parse_entry_dts = `export type * from './tsv_ast.js';\n${locations_reexport}${named_reexport(api_parse_types, dts_specifier(parse_dts), true)}${named_reexport(error_types, dts_specifier('facade_error.d.ts'), true)}${named_reexport(parse_fns, dts_specifier(parse_dts), false)}${lifecycle_dts}`;
	// `@fuzdev/tsv-parse-wasm`'s root carries the `./parse` entry whole, types included
	const parse_entry_reexport = variant === 'parse' ? `export * from './${parse_file}';\n` : '';
	// Everything all three entries share. `wasm_module` is deliberately NOT here:
	// only `index.js` compiles at import and exports it, so declaring it for the
	// browser and `./worker` entries would name an export that does not exist —
	// under a bundler that is a build error TypeScript said was fine, which is a
	// worse failure than a nullable type. Hence one `.d.ts` per entry, and the
	// per-condition `types` in `exports` that lets each be reached.
	const shared_dts = `${parse_entry_reexport}${named_reexport(api_types, dts_specifier(format_dts), true)}${named_reexport(api_strip_types, dts_specifier(strip_dts), true)}${named_reexport(api_imports_types, dts_specifier(imports_dts), true)}${named_reexport(error_types, dts_specifier('facade_error.d.ts'), true)}${named_reexport(format_fns, dts_specifier(format_dts), false)}${named_reexport(strip_fns, dts_specifier(strip_dts), false)}${named_reexport(imports_fns, dts_specifier(imports_dts), false)}${
		classes.length ? `export { ${classes.join(', ')} } from '${dts_module}';\n` : ''
	}${lifecycle_dts}`;

	const index_dts = `${shared_dts}/**
 * The compiled WASM module backing this package's exports, for handing to a
 * worker (\`workerData\` / \`postMessage\`) which then initializes from it via
 * \`${pkg_name}/worker\`'s \`init_sync({module})\` — sharing compiled code across
 * isolates instead of recompiling per worker.
 */
export declare const wasm_module: WebAssembly.Module;
`;

	await pkg.write('index.d.ts', index_dts);
	print(`Created ${pkg_root}/index.d.ts`);

	// The browser and `./worker` entries: the same exports minus `wasm_module`,
	// which neither compiles. `browser.js` IS `worker.js` (the subpath re-exports
	// it), so one declaration file serves both.
	await pkg.write(browser_dts, shared_dts);
	print(`Created ${pkg_root}/${browser_dts}`);

	if (has_parse_exports) {
		// one declaration file for both of the `./parse` entry's conditions: neither exports
		// anything the other lacks
		await pkg.write(parse_dts_file, parse_entry_dts);
		print(`Created ${pkg_root}/${parse_dts_file}`);
	}

	// 5. Copy the variant README, the repo LICENSE and the third-party NOTICE into the package
	// root.

	const readme_src = `crates/tsv_wasm/README_${variant}.md`;
	await stage_file(stage_deps, readme_src, 'README.md');
	print(`Copied ${readme_src} → ${pkg_root}/README.md`);

	await stage_file(stage_deps, 'LICENSE', 'LICENSE');
	print(`Copied LICENSE → ${pkg_root}/LICENSE`);

	// the WHATWG notice for the entity table compiled into the bundle (see THIRD_PARTY_NOTICE)
	await stage_file(stage_deps, THIRD_PARTY_NOTICE.source, THIRD_PARTY_NOTICE.published);
	print(`Copied ${THIRD_PARTY_NOTICE.source} → ${pkg_root}/${THIRD_PARTY_NOTICE.published}`);

	// The facade the entries import — its parse half (with the reconstruction helper
	// index.js/browser.js/index.d.ts re-export, and the AST types) in the parse-capable
	// variants only, and its strip and imports halves in the `all` variant alone.
	const families = {
		format: has_format_exports,
		parse: has_parse_exports,
		strip: has_strip_exports,
		imports: has_imports_exports
	};
	for (const { published, source } of facade_files(families)) {
		await stage_file(stage_deps, source, published);
		print(`Copied ${source} → ${pkg_root}/${published}`);
	}

	if (variant === 'all') {
		// The full-tool package ships the CLI (`tsv` bin); the subsets stay pure libraries.
		await stage_file(stage_deps, `crates/tsv_wasm/npm/${cli_file}`, cli_file);
		print(`Copied crates/tsv_wasm/npm/${cli_file} → ${pkg_root}/${cli_file}`);
	}

	// 6. Patch package.json.

	const pkg_path = `${pkg_root}/package.json`;
	const manifest = JSON.parse(await pkg.read_text('package.json'));

	manifest.name = pkg_name;
	manifest.description = {
		format: 'formatter for Svelte, TypeScript, and CSS',
		parse: 'parser for Svelte, TypeScript, and CSS',
		all:
			'formatter and parser for Svelte, TypeScript, and CSS, a TypeScript type stripper, ' +
			'and an import-records parser'
	}[variant];
	manifest.type = 'module';
	manifest.exports = {
		'./package.json': './package.json',
		// `types` nests INSIDE each condition rather than sitting beside them: the
		// two entries do not have the same exports (only the Node one compiles at
		// import, so only it has `wasm_module`), and a single hoisted `types` would
		// declare that export for the browser build too.
		'.': {
			node: {
				types: './index.d.ts',
				default: './index.js'
			},
			default: {
				types: `./${browser_dts}`,
				default: './browser.js'
			}
		},
		// the no-auto-init entry, reachable from Node and Bun (where the `node`
		// condition would otherwise always resolve the auto-init one)
		'./worker': {
			types: `./${browser_dts}`,
			default: `./${worker_file}`
		},
		// the parse family, on its own entry so a root import never loads the tape decoder:
		// the Node and Bun condition initializes at import, the rest takes the root's `init()`
		...(has_parse_exports
			? {
					'./parse': {
						node: { types: `./${parse_dts_file}`, default: `./${parse_file}` },
						default: { types: `./${parse_dts_file}`, default: `./${parse_browser_file}` }
					}
				}
			: {}),
		// the reconstruction helper alone (a consumer holding a tree — from disk, another
		// process, the native CLI — reaches it without loading the engine); parse-capable
		// variants only, like the helper itself
		...(has_parse_exports ? { './locations': LOCATIONS_EXPORT } : {})
	};
	if (variant === 'all') {
		// No `./` prefix: npm normalizes bin targets to bare relative paths at publish,
		// and its change report words that normalization as the bin being "invalid and
		// removed" (it isn't — the bin survives). Writing the normalized form avoids
		// the scare warning on every publish.
		manifest.bin = { tsv: cli_file };
	}
	manifest.files = [
		'index.js',
		'index.d.ts',
		'browser.js',
		browser_dts,
		worker_file,
		...(has_parse_exports
			? [parse_file, parse_browser_file, parse_dts_file, node_init_file, lazy_file]
			: []),
		main_js,
		dts_file,
		wasm_file,
		...facade_files(families).map((file) => file.published),
		...(variant === 'all' ? [cli_file] : []),
		'README.md',
		'LICENSE',
		THIRD_PARTY_NOTICE.published
	];
	manifest.keywords = [
		'typescript',
		'svelte',
		'css',
		...(has_format_exports ? ['formatter', 'prettier'] : []),
		...(has_parse_exports ? ['parser', 'ast', 'acorn'] : []),
		...(variant === 'all' ? ['cli', 'strip', 'imports'] : []),
		'wasm',
		'webassembly'
	];
	// The registry-identity fields shared with the N-API set (license included —
	// wasm-pack derives 0BSD from tsv_wasm's Cargo.toml, but the bundle also compiles
	// in tsv_html's BSD-3-Clause table, and the module is the authority so every
	// published tsv package presents identically).
	Object.assign(manifest, NPM_SHARED_METADATA);
	// wasm-pack emits `sideEffects: ["./snippets/*"]`, declaring index.js
	// side-effect-free — but its top-level readFileSync + initSync IS the side
	// effect. Without this, a tree-shaking bundler on the `node` condition may
	// bypass the re-export facade and skip initialization entirely.
	// The split variants initialize in `node_init.js`, which both Node entries import.
	manifest.sideEffects = has_parse_exports ? ['./index.js', `./${node_init_file}`] : ['./index.js'];

	// wasm-pack's web-target fields point at the raw glue; `exports` supersedes them,
	// so replace them with the Node facade for pre-`exports` resolvers (an old
	// `moduleResolution: node10` consumer, tooling that reads `main` directly) — the
	// same pair the N-API loader declares, so both package sets resolve alike.
	manifest.main = 'index.js';
	manifest.types = 'index.d.ts';
	delete manifest.module;

	await pkg.write('package.json', JSON.stringify(manifest, null, '\t') + '\n');
	print(`Patched ${pkg_path}: name → ${manifest.name}, version ${manifest.version}`);

	await print_summary(deps, pkg, pkg_root, [...manifest.files, 'package.json']);
	return 0;
}

/** Lists what actually ships (`files[]` + package.json), not everything in
 * the build dir — wasm-pack leaves strays like `tsv_wasm_bg.wasm.d.ts`. */
async function print_summary(
	deps: PatchNpmPackageDeps,
	pkg: FsReadDir,
	dir: string,
	files: string[]
): Promise<void> {
	const entries = [];
	for (const name of files) {
		const info = await pkg.stat(name);
		if (info === null) throw new Error(`${dir}/${name} is missing`);
		entries.push({ name, size: info.size });
	}
	entries.sort((a, b) => b.size - a.size);

	const wasm = entries.find((e) => e.name.endsWith('.wasm'));
	const wasm_gzipped = wasm
		? await gzip_size(require_gzip(deps), `${pkg.path}/${wasm.name}`)
		: null;

	const name_width = Math.max(...entries.map((e) => e.name.length));
	const size_width = Math.max(...entries.map((e) => format_size(e.size).length));

	deps.print(`\nPackage contents (${dir}):`);
	for (const e of entries) {
		const name = e.name.padEnd(name_width);
		const size = format_size(e.size).padStart(size_width);
		const annotation =
			e === wasm && wasm_gzipped !== null ? `  →  ${format_size(wasm_gzipped)} gzipped` : '';
		deps.print(`  ${name}  ${size}${annotation}`);
	}
}
