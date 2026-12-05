/**
 * Binary/WASM size collection and reporting.
 *
 * Collects file sizes for each implementation's compiled binary, plus the JS a consumer
 * loads beside it (`JS_BUNDLES`, bundled at collection time). Native-kind
 * rows are labeled by their binding mechanism: tsv ships an FFI shared library
 * AND an N-API addon; oxc-parser and oxfmt ship N-API `.node` bindings.
 * - tsv: FFI (.so/.dylib/.dll), N-API (.node), and WASM (.wasm)
 * - biome: WASM (.wasm) from node_modules
 * - oxc-parser: N-API (.node) and WASM (.wasm via binding-wasm32-wasi) from node_modules
 * - oxfmt: N-API (.node) from node_modules (no WASM variant)
 * - yuku-parser: N-API (.node) and WASM (.wasm) from node_modules
 * - prettier + the canonical parsers: minified JS bundles built at collection time
 *   (`canonical_bundles.ts` — the one row family that is synthesized, not shipped)
 *
 * Portable across runtimes: uses `node:` builtins (Deno supports them) and the
 * shared `runtime.ts` platform normalizer instead of `Deno.*`. The alternative
 * impls' bindings live in the harness `node_modules` (flat, no version dir),
 * not the Deno npm cache — see benches/js/package.json.
 */

import { execFile } from 'node:child_process';
import { readdir, stat } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';
import {
	napi_loader_checks,
	type StagedCheck,
	staged_staleness,
	wasm_package_checks
} from '../../../scripts/check_staged_freshness.ts';
import {
	build_bundle,
	build_canonical_bundles,
	type CanonicalBundle
} from './canonical_bundles.ts';
import { OXC_WASI_BINDING } from './versions.ts';
import type { ImplementationSet } from './implementations.ts';
import { current_arch, current_os, current_runtime } from './runtime.ts';
import { rsvelte_binary_path } from './rsvelte.ts';
import { pgo_bench_mismatch } from './pgo_bench.ts';
import { type BinaryKind, TSV_ARTIFACTS, type TsvArtifact } from './tsv_artifacts.ts';

const exec_file = promisify(execFile);

/** A collected binary size entry */
export interface BinarySize {
	/** Display label */
	label: string;
	/** Raw on-disk size in bytes */
	bytes: number;
	/**
	 * Gzipped size in bytes (approximates wire size for npm tarballs).
	 * `null` if `gzip` wasn't available on PATH or the file couldn't be read.
	 * Uses `gzip -c` (system default level), matching `scripts/patch_npm_package.ts`.
	 */
	gzip_bytes: number | null;
	/** Binary kind for grouping comparisons */
	kind: BinaryKind;
	/**
	 * Which build a tsv native row is: `pgo` for a profile-guided slot whose bytes the PGO stamp
	 * names (the pair the timed native rows load), `plain` for a size-only build no row executes
	 * or a slot holding bytes the stamp does not name. Absent on every other row. From report
	 * `version` 23.
	 */
	build?: 'pgo' | 'plain';
	/**
	 * The JS a consumer loads beside the binary: a minified bundle of the row's JS entry
	 * (`JS_BUNDLES`), the binary itself left external. A row's whole shipped set is
	 * `bytes + js_bytes`. Absent on a row with no JS beside it (a bare binary, the `js bundle`
	 * rows, which ARE their JS). From report `version` 26.
	 */
	js_bytes?: number;
	/** `js_bytes` gzipped the way `gzip_bytes` is; `null` when gzip is unavailable. */
	js_gzip_bytes?: number | null;
}

/**
 * Display labels — also the identity keys for the ratio-anchor lookups in
 * `build_display_entries`, so the producer (`collect_binary_sizes`) and the
 * consumer must reference the same constant. Renaming a label here updates both.
 *
 * tsv's own rows are PRODUCED from `lib/tsv_artifacts.ts`, so only the three that
 * `build_display_entries` anchors on appear here, forwarded from that table — the
 * other four tsv builds it reports are labelled there and looked up by nobody. A
 * fourth anchor is one more forward, not a second spelling.
 */
const LABELS = {
	tsv_ffi: TSV_ARTIFACTS.tsv_ffi.label,
	tsv_napi: TSV_ARTIFACTS.tsv_napi.label,
	tsv_wasm: TSV_ARTIFACTS.tsv_wasm.label,
	biome_wasm: 'biome (wasm)',
	dprint_wasm: 'dprint (wasm)',
	oxc_parser_napi: 'oxc-parser (napi)',
	oxfmt_napi: 'oxfmt (napi)',
	oxc_parser_wasm: 'oxc-parser (wasm)',
	oxc_combined_napi: 'oxc-parser+oxfmt (napi)',
	yuku_parser_napi: 'yuku-parser (napi)',
	yuku_parser_wasm: 'yuku-parser (wasm)',
	malva_wasm: 'malva (wasm)',
	markup_wasm: 'markup_fmt (wasm)',
	rsvelte_fmt_native: 'rsvelte-fmt (binary)',
	rsvelte_parse_napi: 'rsvelte compiler (napi)',
	swc_napi: 'swc (napi)'
} as const;

/** One row's JS entry (`JS_BUNDLES`). */
interface JsBundle extends Omit<CanonicalBundle, 'label'> {
	/**
	 * For a tsv row: the checks dating the staged package its entry reads
	 * (`scripts/check_staged_freshness.ts`). A stale or absent staging leaves the row's JS
	 * absent rather than sizing JS older than the binary beside it.
	 */
	staged?: () => StagedCheck[];
}

/**
 * Bundle one row's JS, or `null` (with the cause on stderr) when its staging is stale or the
 * bundle fails to build.
 */
async function build_js_bundle(label: string, bundle: JsBundle): Promise<string | null> {
	for (const check of bundle.staged?.() ?? []) {
		const stale = await staged_staleness(check);
		if (stale !== undefined) {
			console.error(
				`⚠ size bundle "${label} (js)" not built: ${stale.reason} — run \`${check.rebuild}\``
			);
			return null;
		}
	}
	return build_bundle({ label: `${label} (js)`, ...bundle });
}

/** Every binary a size row counts, left out of its JS bundle. */
const BINARY_EXTERNALS = ['*.node', '*.wasm'] as const;

/**
 * The JS entry of each row whose package ships JS beside its binary, by row label — the
 * bundles `collect_binary_sizes` adds as `js_bytes`, so a row reads as the whole set a consumer
 * loads. Each entry module under `size_bundles/` names the scope it covers. tsv's entries read
 * the STAGED packages (`build:packages`, `build_napi_packages.ts --loader-only`), the JS that
 * publishes. A row absent here ships no JS of its own: `dprint (wasm)` / `malva (wasm)` /
 * `markup_fmt (wasm)` share one host (`@dprint/formatter`, counted on `dprint (wasm)`), and the
 * native size-only builds and `rsvelte-fmt (binary)` are loaded by no JS.
 */
const JS_BUNDLES: Record<string, JsBundle> = {
	[LABELS.tsv_napi]: {
		entry: 'js_tsv_napi',
		platform: 'deno',
		external: BINARY_EXTERNALS,
		staged: napi_loader_checks
	},
	[LABELS.tsv_wasm]: {
		entry: 'js_tsv_wasm',
		external: BINARY_EXTERNALS,
		staged: () => wasm_package_checks('all')
	},
	[TSV_ARTIFACTS.tsv_parse_wasm.label]: {
		entry: 'js_tsv_parse_wasm',
		external: BINARY_EXTERNALS,
		staged: () => wasm_package_checks('parse')
	},
	[TSV_ARTIFACTS.tsv_format_wasm.label]: {
		entry: 'js_tsv_format_wasm',
		external: BINARY_EXTERNALS,
		staged: () => wasm_package_checks('format')
	},
	[LABELS.biome_wasm]: {
		entry: 'js_biome',
		// js-api's other-host glue, which a bundler-target consumer never loads
		external: [...BINARY_EXTERNALS, '@biomejs/wasm-nodejs', '@biomejs/wasm-web']
	},
	[LABELS.dprint_wasm]: { entry: 'js_dprint', external: BINARY_EXTERNALS },
	[LABELS.oxc_parser_napi]: {
		entry: 'js_oxc_parser',
		platform: 'deno',
		external: BINARY_EXTERNALS
	},
	[LABELS.oxfmt_napi]: {
		entry: 'js_oxfmt',
		platform: 'deno',
		// The bundle counts what the entry can REACH, and oxfmt reaches a whole prettier (its
		// dist ships it, imported lazily for the languages it hands to prettier — embedded CSS,
		// Markdown, …), so most of this row's JS loads only for those. Counted anyway: it ships,
		// and a consumer's bundler deploys it. The plugins below are optional peers it does not.
		external: [
			...BINARY_EXTERNALS,
			'@astrojs/compiler-rs',
			'@prettier/plugin-oxc',
			'@prettier/plugin-hermes',
			'prettier-plugin-marko',
			'@zackad/prettier-plugin-twig',
			'@prettier/plugin-pug',
			'@shopify/prettier-plugin-liquid'
		]
	},
	[LABELS.oxc_parser_wasm]: { entry: 'js_oxc_parser_wasm', external: BINARY_EXTERNALS },
	// `#wasm` is yuku's wasm core inlined as base64 — the fallback a host with the addon
	// never instantiates, and on the wasm row the same core its binary row counts as a file
	// (the row loads `@yuku-toolchain/wasm`'s `yuku.wasm`, never the inlined copy).
	[LABELS.yuku_parser_napi]: {
		entry: 'js_yuku_parser',
		platform: 'deno',
		external: [...BINARY_EXTERNALS, '#wasm']
	},
	[LABELS.yuku_parser_wasm]: {
		entry: 'js_yuku_parser_wasm',
		external: [...BINARY_EXTERNALS, '#wasm']
	},
	[LABELS.rsvelte_parse_napi]: {
		entry: 'js_rsvelte_parse',
		platform: 'deno',
		external: BINARY_EXTERNALS
	},
	[LABELS.swc_napi]: {
		entry: 'js_swc',
		platform: 'deno',
		// the WASI fallback a host with a native binding never loads
		external: [...BINARY_EXTERNALS, '*/swc.wasi.cjs', '@swc/wasm']
	}
};

/** Absolute path to the bench harness's `node_modules` (where the alternative
 * impls and their native/wasm bindings install — the single dep tree both
 * runtimes consume; see package.json). Bindings sit at `<scope>/<pkg>/...`
 * with no version subdirectory (unlike the old Deno npm cache). */
function node_modules_dir(): string {
	return fileURLToPath(new URL('../node_modules', import.meta.url));
}

/** Get platform string for npm native binding packages (e.g., "linux-x64").
 * Translates the shared normalizer's Rust-style names to npm's. */
function get_npm_platform(): { os: string; arch: string } {
	const os = current_os() === 'windows' ? 'win32' : current_os();
	const arch =
		current_arch() === 'x86_64' ? 'x64' : current_arch() === 'aarch64' ? 'arm64' : current_arch();
	return { os, arch };
}

/** Try to stat a file and return its size, or null if it doesn't exist */
async function file_size(path: string): Promise<number | null> {
	try {
		return (await stat(path)).size;
	} catch {
		return null;
	}
}

/**
 * Return the gzipped size of a file, or `null` if gzip isn't available or
 * the file can't be read. Shells out to `gzip -c` (system default level) so
 * the number matches what `patch_npm_package.ts` reports — Deno's
 * CompressionStream uses a different default level and runs ~2% high.
 */
async function gzip_size(path: string): Promise<number | null> {
	try {
		// `encoding: 'buffer'` so `stdout` is the raw gzip bytes (a string would
		// corrupt the binary and miscount). `maxBuffer` lifted well above the
		// default 1 MB, which biome's gzipped wasm alone exceeds many times over.
		// Works under both runtimes (Deno's node:child_process needs the bench's
		// `--allow-env`/`--allow-run`).
		const { stdout } = await exec_file('gzip', ['-c', path], {
			encoding: 'buffer',
			maxBuffer: 256 * 1024 * 1024
		});
		return (stdout as unknown as Buffer).length;
	} catch {
		// Subprocess failed to spawn — gzip not on PATH (likely Windows without WSL).
		return null;
	}
}

/** What `collect_binary_sizes` measured, and what it reached for and didn't find. */
export interface CollectedBinarySizes {
	/** One row per artifact present on disk. */
	sizes: BinarySize[];
	/**
	 * Labels reached for but absent — the table's composition disclosure.
	 *
	 * Two different facts share this list, told apart by the label. A **tsv**
	 * variant (`tsv format (ffi)`, `tsv-parse-wasm`, …) is absent whenever its
	 * optional build task hasn't been run, which is routine on a machine that
	 * built only what it measures; the full `npm run bench` builds them all. A
	 * **third-party** label is absent although its impl initialized, which means
	 * the package shipped no artifact where this module looks — a stale path here,
	 * or an upstream layout change. The one third-party label with a benign
	 * reading is `oxc-parser (wasm)`: its binding lives in no manifest
	 * (`OXC_WASI_BINDING`, force-fetched by `npm run bench:install`), so a plain
	 * `npm install` leaves it absent with nothing else wrong.
	 */
	absent: string[];
}

/** A pre-gzip staged entry: known label/bytes/kind plus the path to compress. */
type StagedEntry = { entry: Omit<BinarySize, 'gzip_bytes'>; path: string };

/**
 * Staging state: the rows found, and the labels reached-for but absent.
 *
 * The absent list exists because this table is the one part of the report whose
 * COMPOSITION varies by machine — a row is emitted only if its file is on disk, so
 * without it an unbuilt artifact leaves no trace at all, and a committed report's row
 * set silently describes the producer's build state rather than the release. The
 * ratios read the same either way (`biome is Nx tsv`), which is what makes the
 * omission easy to miss.
 */
interface SizeStaging {
	found: StagedEntry[];
	absent: string[];
}

/** Add an entry for `path` if the file exists, else record the label as absent. */
async function push_size(
	out: SizeStaging,
	label: string,
	kind: BinaryKind,
	path: string,
	build?: 'pgo' | 'plain'
): Promise<void> {
	const bytes = await file_size(path);
	if (bytes !== null) {
		out.found.push({ entry: { label, bytes, kind, ...(build ? { build } : {}) }, path });
	} else out.absent.push(label);
}

/** Resolve the first existing file (by extension) under any of the candidate dirs. */
async function resolve_first(
	dirs: string[],
	ext: string
): Promise<{ path: string; bytes: number } | null> {
	for (const dir of dirs) {
		try {
			for (const e of await readdir(dir, { withFileTypes: true })) {
				if (e.isFile() && e.name.endsWith(ext)) {
					const path = `${dir}/${e.name}`;
					const bytes = await file_size(path);
					if (bytes !== null) return { path, bytes };
				}
			}
		} catch {
			// directory missing — try next candidate
		}
	}
	return null;
}

/** Stage an entry resolved by scanning `dirs` for the first file ending in `ext`. */
async function push_resolved(
	out: SizeStaging,
	label: string,
	kind: BinaryKind,
	dirs: string[],
	ext: string
): Promise<void> {
	const found = await resolve_first(dirs, ext);
	if (found !== null) {
		out.found.push({ entry: { label, bytes: found.bytes, kind }, path: found.path });
	} else {
		out.absent.push(label);
	}
}

/**
 * Candidate cache dirs for a NAPI native binding, newest layout first. npm
 * ships per-libc variants (`-gnu`, `-musl`) plus a libc-agnostic fallback.
 */
function napi_binding_dirs(
	node_modules: string,
	scope_pkg: string,
	os: string,
	arch: string
): string[] {
	return [
		`${node_modules}/${scope_pkg}-${os}-${arch}-gnu`,
		`${node_modules}/${scope_pkg}-${os}-${arch}-musl`,
		`${node_modules}/${scope_pkg}-${os}-${arch}`
	];
}

/**
 * Which build a tsv artifact on disk is: a profile-guided slot is `pgo` only when the PGO
 * stamp names its bytes (`pgo_bench_mismatch`), else `plain`; a plain build is `plain`; a
 * wasm bundle carries none.
 */
function artifact_build(artifact: TsvArtifact): 'pgo' | 'plain' | undefined {
	if (artifact.pgo_world !== undefined) {
		return pgo_bench_mismatch(artifact.pgo_world, artifact.path) === null ? 'pgo' : 'plain';
	}
	return artifact.build;
}

/**
 * Collect binary sizes for all implementations.
 *
 * Uses known paths for tsv binaries (relative to project root)
 * and node_modules paths for npm packages. Computes gzipped size
 * alongside raw size; gzip is shelled out and parallelized across all
 * collected entries, so adding it costs roughly the slowest single
 * compression (biome's wasm, by far the largest, dominates).
 *
 * Takes the initialized REGISTRY rather than a parallel list of `has_*` booleans.
 * That list was a second place to remember an impl, and the caller silently fell
 * behind it — three rows shipped with flags nothing ever passed, so a tool whose
 * init failed would still have been sized here (its package is installed either
 * way) and printed a size row with no benchmark row beside it. Reading `impls`
 * directly means an impl exists in exactly one place.
 */
export async function collect_binary_sizes(
	impls: ImplementationSet
): Promise<CollectedBinarySizes> {
	const node_modules = node_modules_dir();

	// Stage 1: collect (label, kind, path) for everything that exists, and the
	// labels reached-for but absent (see `SizeStaging`).
	const staged: SizeStaging = { found: [], absent: [] };

	// tsv's own artifacts — every build the table reports, executed or size-only,
	// from the one table the freshness guard reads too (`lib/tsv_artifacts.ts`
	// carries each entry's rationale). Unconditional: `native`/`wasm` are required
	// impls, so an absent BUILD still shows up as `absent` below.
	for (const artifact of Object.values(TSV_ARTIFACTS)) {
		await push_size(staged, artifact.label, artifact.kind, artifact.path, artifact_build(artifact));
	}

	// The canonical toolchain — prettier and the canonical parsers, as the minimal JS
	// bundles `canonical_bundles.ts` builds now. Unconditional like tsv's own rows:
	// `canonical` is a required impl, so a bundle that failed to build shows up as
	// `absent` rather than leaving no trace.
	for (const { bundle, path } of await build_canonical_bundles()) {
		if (path !== null) await push_size(staged, bundle.label, 'js', path);
		else staged.absent.push(bundle.label);
	}

	// biome WASM
	if (impls.biome) {
		await push_resolved(
			staged,
			LABELS.biome_wasm,
			'wasm',
			[`${node_modules}/@biomejs/wasm-bundler`],
			'.wasm'
		);
	}

	// dprint WASM (the `dprint-plugin-typescript` plugin — TS/JS only, so this is
	// scope-matched against the format-only builds, not the full tsv bundle)
	if (impls.dprint) {
		await push_resolved(
			staged,
			LABELS.dprint_wasm,
			'wasm',
			[`${node_modules}/@dprint/typescript`],
			'.wasm'
		);
	}

	// oxc-parser + oxfmt
	if (impls.oxc) {
		const { os: npm_os, arch: npm_arch } = get_npm_platform();

		await push_resolved(
			staged,
			LABELS.oxc_parser_napi,
			'native',
			napi_binding_dirs(node_modules, '@oxc-parser/binding', npm_os, npm_arch),
			'.node'
		);

		// oxfmt native binding (0.50.0+: @oxfmt/binding-{platform}; pre-0.49: @oxfmt/{platform}).
		await push_resolved(
			staged,
			LABELS.oxfmt_napi,
			'native',
			napi_binding_dirs(node_modules, '@oxfmt/binding', npm_os, npm_arch),
			'.node'
		);

		// oxc-parser WASM binding — named from the shared constant, so this lookup
		// tracks whatever `install_deps.ts` fetched and `check_node_modules.ts` graded.
		await push_resolved(
			staged,
			LABELS.oxc_parser_wasm,
			'wasm',
			[`${node_modules}/${OXC_WASI_BINDING}`],
			'.wasm'
		);
	}

	// yuku — parse-only in both rows (yuku's printer is no formatter row), so the
	// row a reader should pair each against is the parse-only tsv build (`tsv parse
	// (ffi)` / `tsv-parse-wasm`); against a bundle carrying the printers it would
	// size a scope difference and read as an engine one. The emitted `vs tsv` ratio
	// does NOT make that pairing — every row anchors on the full build (see
	// `build_display_entries`), so the parse-only rows are listed for the reader to
	// pair up, same as for `oxc-parser` and `dprint`. ⚠ Neither artifact is a
	// parse-only build either: both are yuku's whole CORE (the addon in
	// `@yuku-toolchain/<os>-<arch>`, the module in `@yuku-toolchain/wasm`), which also
	// carries its analyzer and printer, so a reader pairing them with the parse-only
	// tsv rows is still comparing a wider scope on yuku's side. The wasm package is a
	// plain dep on every host (no `cpu: wasm32` metadata), so unlike oxc's wasi binding
	// it needs no force-fetch to be present.
	// Either core present means the engine ran — one pair of size rows covers both.
	if (impls.yuku || impls.yuku_wasm) {
		const { os: npm_os, arch: npm_arch } = get_npm_platform();

		await push_resolved(
			staged,
			LABELS.yuku_parser_napi,
			'native',
			[`${node_modules}/@yuku-toolchain/${npm_os}-${npm_arch}`],
			'.node'
		);

		await push_resolved(
			staged,
			LABELS.yuku_parser_wasm,
			'wasm',
			[`${node_modules}/@yuku-toolchain/wasm`],
			'.wasm'
		);
	}

	// rsvelte-fmt — a standalone EXECUTABLE, not a binding, so it's the one
	// native row that isn't scope-matched to a tsv artifact: it carries a CLI
	// (arg parsing, file discovery, config) plus the whole oxc formatter for
	// JS/TS/CSS alongside its Svelte engine, where `tsv (ffi)` is a bare library.
	// Listed anyway because omitting the only other Rust Svelte formatter from a
	// size table that lists every other alternative would read as an oversight;
	// read it as "what that tool ships", not as an engine-size comparison.
	// The platform-binary lookup is the only path here that can come up empty
	// BEFORE a file test, so it records the absence itself — every other reach is
	// a path handed to `push_size`/`push_resolved`, which record their own.
	if (impls.rsvelte) {
		const rsvelte_bin = rsvelte_binary_path();
		if (rsvelte_bin !== null) {
			await push_size(staged, LABELS.rsvelte_fmt_native, 'native', rsvelte_bin);
		} else {
			staged.absent.push(LABELS.rsvelte_fmt_native);
		}
	}

	// malva — dprint's CSS plugin wasm. Scope-matched to nothing tsv ships exactly
	// (tsv has no CSS-only build), so pair it against `tsv-format-wasm` in the
	// knowledge that malva formats one language where that build formats three.
	if (impls.malva) {
		await push_resolved(
			staged,
			LABELS.malva_wasm,
			'wasm',
			[`${node_modules}/dprint-plugin-malva`],
			'.wasm'
		);
	}

	// markup_fmt — dprint's Svelte (markup) plugin wasm, alone. Its row formats a
	// component with the dprint and malva plugins beside it (each sized above), so
	// formatting Svelte this way loads all three; this row is the markup layer.
	if (impls.markup) {
		await push_resolved(
			staged,
			LABELS.markup_wasm,
			'wasm',
			[`${node_modules}/dprint-plugin-markup`],
			'.wasm'
		);
	}

	// rsvelte's N-API addon — the artifact behind the `rsvelte-parse` rows, and like
	// `rsvelte-fmt (binary)` NOT scope-matched to a tsv build: it carries the whole
	// compiler plus `svelte2tsx`, HMR diffing and a resolver, where the rows measure
	// only its parser. Read it as "what that addon ships".
	if (impls.rsvelte_parse) {
		const { os: npm_os, arch: npm_arch } = get_npm_platform();
		await push_resolved(
			staged,
			LABELS.rsvelte_parse_napi,
			'native',
			napi_binding_dirs(node_modules, '@rsvelte/vite-plugin-svelte-native', npm_os, npm_arch),
			'.node'
		);
	}

	// swc — the same disclosure, more so: this `.node` is an entire compiler
	// (transforms, minifier, bundler entry points) where the row measures `parseSync`
	// alone, so it is the least scope-matched native entry in the table. Listed
	// because a table that sizes every other alternative would read as hiding it.
	if (impls.swc) {
		const { os: npm_os, arch: npm_arch } = get_npm_platform();
		await push_resolved(
			staged,
			LABELS.swc_napi,
			'native',
			napi_binding_dirs(node_modules, '@swc/core', npm_os, npm_arch),
			'.node'
		);
	}

	// Stage 2: bundle each found row's JS (`JS_BUNDLES`), in parallel. A row whose bundle fails
	// keeps its binary size and lists `<label> (js)` as absent, so a size missing its JS is
	// never read as a whole set.
	const js_paths = await Promise.all(
		staged.found.map(({ entry }) => {
			const bundle = JS_BUNDLES[entry.label];
			return bundle === undefined ? null : build_js_bundle(entry.label, bundle);
		})
	);
	staged.found.forEach(({ entry }, i) => {
		if (JS_BUNDLES[entry.label] !== undefined && js_paths[i] === null) {
			staged.absent.push(`${entry.label} (js)`);
		}
	});

	// Stage 3: size and gzip every collected file in parallel.
	const [gzipped, js_sizes] = await Promise.all([
		Promise.all(staged.found.map((s) => gzip_size(s.path))),
		Promise.all(
			js_paths.map(async (path) =>
				path === null
					? null
					: { bytes: (await file_size(path)) ?? 0, gzip_bytes: await gzip_size(path) }
			)
		)
	]);

	return {
		sizes: staged.found.map(({ entry }, i) => {
			const js = js_sizes[i];
			return {
				...entry,
				gzip_bytes: gzipped[i],
				...(js === null ? {} : { js_bytes: js.bytes, js_gzip_bytes: js.gzip_bytes })
			};
		}),
		absent: staged.absent
	};
}

/**
 * Format an ARTIFACT size, decimal units (`B`/`KB`/`MB`, 1000-based).
 *
 * Module-local, and one of the repo's byte formatters that ALL share this
 * decimal convention: `lib/corpus.ts`'s `format_mb` (corpus totals, the one every
 * corpus-size printer routes through), `diagnostics/corpus_stats.ts`'s
 * `format_corpus_size`, `corpus_compare_format.ts`'s `format_source_size`, and
 * `scripts/size.ts`'s `format_size` (shipped artifacts, publish-side). They differ
 * in tiering and spacing, never in what a `MB` means — a size and the `MB/s` rate
 * over it get read against each other, and two conventions under one label made a
 * larger corpus print as fewer MB than a smaller one. These were all named
 * `format_bytes` once, which made carrying one module's answer to another easy;
 * this one stays unexported so a new caller reaches for the named one instead.
 */
function format_bytes(bytes: number): string {
	if (bytes >= 1_000_000) {
		return `${(bytes / 1_000_000).toFixed(1)} MB`;
	} else if (bytes >= 1_000) {
		return `${(bytes / 1_000).toFixed(1)} KB`;
	}
	return `${bytes} B`;
}

/** What a row's size counts, for both report halves. */
const JS_NOTE =
	'Each size is the whole set a consumer loads: the binary plus a minified bundle of the JS ' +
	'entry beside it (`of which JS`; entries in `benches/js/size_bundles/js_*.ts`), and `vs tsv` ' +
	'compares those totals.';

/**
 * The sentence naming what `vs tsv` divides by. The native anchor is RUNTIME-DEPENDENT
 * (FFI under Deno, N-API under Node/Bun), so the same third-party artifact reads a
 * different ratio in two sibling reports; unnamed, that read as the artifact moving.
 */
function anchor_note(native_anchor: string | null): string {
	const native = native_anchor === null ? 'no tsv native artifact on disk' : `\`${native_anchor}\``;
	return (
		`\`vs tsv\` divides native rows by ${native} — the binding this runtime benchmarks ` +
		'(FFI under Deno, N-API under Node/Bun), so the same artifact reads a different ratio in ' +
		'the deno and node/bun reports — and wasm and js-bundle rows by `tsv-wasm`, the ' +
		'portable artifact a JS bundle stands beside.' +
		(native_anchor === LABELS.tsv_ffi
			? ' `tsv (ffi)` is a C library no JS loads, so against it a native row’s loader JS is ' +
				'counted on one side only.'
			: '')
	);
}

/**
 * The sentence naming which build each tsv native size is (`BinarySize.build`), or `null`
 * when no tsv native row carries one.
 */
function build_note(sizes: BinarySize[]): string | null {
	const of = (build: 'pgo' | 'plain'): string[] =>
		sizes.filter((s) => s.build === build).map((s) => `\`${s.label}\``);
	const pgo = of('pgo');
	const plain = of('plain');
	if (pgo.length === 0 && plain.length === 0) return null;
	const parts: string[] = [];
	if (pgo.length > 0) {
		parts.push(
			`${pgo.join(' and ')} ${pgo.length === 1 ? 'is' : 'are'} the profile-guided build the native rows time`
		);
	}
	if (plain.length > 0) {
		parts.push(
			`${plain.join(' and ')} ${plain.length === 1 ? 'is a plain build' : 'are plain builds'}, sized only`
		);
	}
	return `Of tsv's native rows, ${parts.join('; ')}.`;
}

/**
 * Whether a row's total is whole: it carries its JS, or ships none (`JS_BUNDLES` names no entry
 * for it). The combined oxc row stands for its two halves, so it is whole when it carries JS.
 */
export function js_complete(entry: BinarySize): boolean {
	return (
		entry.js_bytes !== undefined ||
		!(entry.label in JS_BUNDLES || entry.label === LABELS.oxc_combined_napi)
	);
}

/** A row's whole shipped set: its binary plus the JS beside it (`BinarySize.js_bytes`). */
export function total_bytes(entry: BinarySize): number {
	return entry.bytes + (entry.js_bytes ?? 0);
}

/** `total_bytes` gzipped, or `null` when either part's gzip is unavailable. */
export function total_gzip_bytes(entry: BinarySize): number | null {
	if (entry.gzip_bytes === null) return null;
	if (entry.js_bytes === undefined) return entry.gzip_bytes;
	return entry.js_gzip_bytes == null ? null : entry.gzip_bytes + entry.js_gzip_bytes;
}

/** Display row: an entry plus ratios vs tsv on raw and gzipped bytes. */
interface DisplayRow {
	entry: BinarySize;
	ratio: number | null;
	gzip_ratio: number | null;
}

/** Build display entries grouped by kind, with combined oxc and ratios */
function build_display_entries(sizes: BinarySize[]): {
	wasm_entries: DisplayRow[];
	native_entries: DisplayRow[];
	/** The synthesized canonical bundles (`canonical_bundles.ts`). */
	js_entries: DisplayRow[];
	/** The label the native `vs tsv` column divides by (`null` when no tsv native artifact is on disk). */
	native_anchor: string | null;
} {
	// Native "vs tsv" anchor: the binding THIS runtime actually benchmarks — FFI
	// under Deno, N-API under Node/Bun — so the native ratios compare against the
	// row that produced the run's native timing, and a Node-only build (FFI lib
	// absent) still gets a populated anchor. Falls back to the FFI lib when the
	// runtime's own native binding isn't on disk.
	const native_anchor_label = current_runtime() === 'deno' ? LABELS.tsv_ffi : LABELS.tsv_napi;
	const tsv_native =
		sizes.find((s) => s.label === native_anchor_label) ??
		sizes.find((s) => s.label === LABELS.tsv_ffi);
	// "vs tsv" wasm anchor: the flagship full build (`tsv-wasm`), the artifact the
	// bench executes — identical `.wasm` across runtimes (only the JS glue differs).
	const tsv_wasm = sizes.find((s) => s.label === LABELS.tsv_wasm);

	const wasm_sizes = sizes.filter((s) => s.kind === 'wasm');
	const native_sizes = sizes.filter((s) => s.kind === 'native');
	const js_sizes = sizes.filter((s) => s.kind === 'js');

	// Build combined oxc-parser+oxfmt entry if both exist. Combined gzip is
	// the sum of the parts' gzipped sizes; that overstates wire size slightly
	// (two streams don't share a dictionary) but matches how npm ships them
	// — each binding is its own tarball.
	const oxc_parser = native_sizes.find((s) => s.label === LABELS.oxc_parser_napi);
	const oxfmt_entry = native_sizes.find((s) => s.label === LABELS.oxfmt_napi);
	const combined_oxc: BinarySize | null =
		oxc_parser && oxfmt_entry
			? {
					label: LABELS.oxc_combined_napi,
					bytes: oxc_parser.bytes + oxfmt_entry.bytes,
					gzip_bytes:
						oxc_parser.gzip_bytes !== null && oxfmt_entry.gzip_bytes !== null
							? oxc_parser.gzip_bytes + oxfmt_entry.gzip_bytes
							: null,
					kind: 'native',
					...(oxc_parser.js_bytes !== undefined && oxfmt_entry.js_bytes !== undefined
						? {
								js_bytes: oxc_parser.js_bytes + oxfmt_entry.js_bytes,
								js_gzip_bytes:
									oxc_parser.js_gzip_bytes != null && oxfmt_entry.js_gzip_bytes != null
										? oxc_parser.js_gzip_bytes + oxfmt_entry.js_gzip_bytes
										: null
							}
						: {})
				}
			: null;

	// A total missing the JS its row ships (a stale staging, a bundle that failed) is not
	// the whole set the note says `vs tsv` compares, so a ratio over one is left out.
	function ratio_to(entry: BinarySize, reference: BinarySize | undefined): number | null {
		if (!reference || entry === reference) return null;
		if (!js_complete(entry) || !js_complete(reference)) return null;
		return total_bytes(entry) / total_bytes(reference);
	}

	function gzip_ratio_to(entry: BinarySize, reference: BinarySize | undefined): number | null {
		if (!reference || entry === reference) return null;
		if (!js_complete(entry) || !js_complete(reference)) return null;
		const gzip = total_gzip_bytes(entry);
		const reference_gzip = total_gzip_bytes(reference);
		if (gzip === null || reference_gzip === null) return null;
		return gzip / reference_gzip;
	}

	function row(entry: BinarySize, reference: BinarySize | undefined): DisplayRow {
		return {
			entry,
			ratio: ratio_to(entry, reference),
			gzip_ratio: gzip_ratio_to(entry, reference)
		};
	}

	const wasm_entries = wasm_sizes.map((entry) => row(entry, tsv_wasm));
	const js_entries = js_sizes.map((entry) => row(entry, tsv_wasm));

	const native_entries: DisplayRow[] = [];
	for (const entry of native_sizes) {
		native_entries.push(row(entry, tsv_native));
		if (entry === tsv_native && combined_oxc) {
			native_entries.push(row(combined_oxc, tsv_native));
		}
	}

	return { wasm_entries, native_entries, js_entries, native_anchor: tsv_native?.label ?? null };
}

/** Format a gzipped byte count or fall back to em-dash when unavailable. */
function format_gzip_bytes(bytes: number | null): string {
	return bytes === null ? '—' : format_bytes(bytes);
}

/** Format a ratio (e.g. "1.3x"), or em-dash when missing/self. */
function format_ratio(ratio: number | null): string {
	return ratio === null ? '—' : `${ratio.toFixed(1)}x`;
}

/** A row's JS part, or em-dash for a row with none. */
function format_js_bytes(entry: BinarySize): string {
	return entry.js_bytes === undefined ? '—' : format_bytes(entry.js_bytes);
}

/** True if any row has a gzipped size — i.e., gzip ran successfully somewhere. */
function any_gzipped(rows: DisplayRow[]): boolean {
	return rows.some((r) => r.entry.gzip_bytes !== null);
}

/** Generate binary size comparison report (plain text) */
export function generate_binary_size_report(sizes: BinarySize[]): string | null {
	if (sizes.length === 0) return null;

	const { wasm_entries, native_entries, js_entries, native_anchor } = build_display_entries(sizes);
	const all_rows = [...wasm_entries, ...native_entries, ...js_entries];
	const show_gzip = any_gzipped(all_rows);

	const max_label_len = Math.max(...all_rows.map((r) => r.entry.label.length));

	function format_row({ entry, ratio, gzip_ratio }: DisplayRow): string {
		const size_str = format_bytes(total_bytes(entry)).padStart(10);
		const js_str = `  js ${format_js_bytes(entry).padStart(8)}`;
		const gzip_str = show_gzip
			? `  gz ${format_gzip_bytes(total_gzip_bytes(entry)).padStart(8)}`
			: '';
		const ratio_str =
			ratio !== null
				? `  (${ratio.toFixed(1)}x tsv${
						show_gzip && gzip_ratio !== null ? `, ${gzip_ratio.toFixed(1)}x gz` : ''
					})`
				: '';
		return `  ${entry.label.padEnd(max_label_len)} ${size_str}${js_str}${gzip_str}${ratio_str}`;
	}

	const lines: string[] = [];
	lines.push('');
	lines.push('-'.repeat(80));
	lines.push('BINARY SIZES:');

	if (wasm_entries.length > 0) {
		lines.push('');
		lines.push('  WASM modules:');
		for (const r of wasm_entries) lines.push('  ' + format_row(r));
	}

	if (native_entries.length > 0) {
		lines.push('');
		lines.push('  Native binaries:');
		for (const r of native_entries) lines.push('  ' + format_row(r));
	}

	if (js_entries.length > 0) {
		lines.push('');
		lines.push('  JS bundles (synthesized — minified, tree-shaken):');
		for (const r of js_entries) lines.push('  ' + format_row(r));
	}

	lines.push('');
	lines.push(`  ${anchor_note(native_anchor)}`);
	const builds = build_note(sizes);
	if (builds !== null) lines.push(`  ${builds}`);
	lines.push(`  ${JS_NOTE}`);
	if (show_gzip) {
		lines.push('  Gzipped column ≈ the artifact’s wire size (`gzip -c`, system default level).');
	}

	return lines.join('\n');
}

/** Generate binary size comparison report (markdown table) */
export function generate_binary_size_markdown(sizes: BinarySize[]): string | null {
	if (sizes.length === 0) return null;

	const { wasm_entries, native_entries, js_entries, native_anchor } = build_display_entries(sizes);
	const show_gzip = any_gzipped([...wasm_entries, ...native_entries, ...js_entries]);

	const lines: string[] = [];
	lines.push('## Binary Sizes\n');
	if (show_gzip) {
		lines.push('| Binary | Size | of which JS | Gzipped | vs tsv | vs tsv (gz) |');
		lines.push('| --- | ---: | ---: | ---: | ---: | ---: |');
	} else {
		lines.push('| Binary | Size | of which JS | vs tsv |');
		lines.push('| --- | ---: | ---: | ---: |');
	}

	function add_rows(rows: DisplayRow[]): void {
		for (const { entry, ratio, gzip_ratio } of rows) {
			const cells = show_gzip
				? [
						entry.label,
						format_bytes(total_bytes(entry)),
						format_js_bytes(entry),
						format_gzip_bytes(total_gzip_bytes(entry)),
						format_ratio(ratio),
						format_ratio(gzip_ratio)
					]
				: [
						entry.label,
						format_bytes(total_bytes(entry)),
						format_js_bytes(entry),
						format_ratio(ratio)
					];
			lines.push(`| ${cells.join(' | ')} |`);
		}
	}

	add_rows(wasm_entries);
	add_rows(native_entries);
	add_rows(js_entries);

	const builds = build_note(sizes);
	lines.push('');
	lines.push(
		`_${anchor_note(native_anchor)}${builds === null ? '' : ` ${builds}`} ${JS_NOTE}${
			show_gzip
				? ' Gzipped ≈ the artifact’s wire size (`gzip -c`, system default level; the `tsv (napi)` platform package also ships the `tsv` CLI binary, so its tarball is larger than this row). `vs tsv (gz)` compares gzipped bytes; `vs tsv` compares raw on-disk bytes.'
				: ''
		}${
			js_entries.length > 0
				? ' The `js bundle` rows are SYNTHESIZED, not shipped: the canonical tools publish no single artifact, so each is a minified, tree-shaken bundle of the minimum one capability needs (`benches/js/size_bundles/`), built by `deno bundle` during this run.'
				: ''
		}_`
	);

	return lines.join('\n');
}
