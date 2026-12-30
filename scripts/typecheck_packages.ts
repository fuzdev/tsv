/**
 * Type-checks the STAGED npm packages' published declarations the way a consumer's
 * compiler sees them: each package is installed into a temp consumer project's
 * `node_modules` (a copy of its `package.json` plus exactly the `files` it declares, so a
 * declaration missing from `files` is missing here too), and TypeScript resolves every
 * import through the package's `exports` map, conditions included.
 *
 * What it grades, per package — the three wasm packages and the native `@fuzdev/tsv`
 * loader:
 *
 * - every exported subpath — the root, `./worker` (wasm), `./parse` and `./locations`
 *   (parse-capable; the parse-only package's root graded as a parser too) —
 *   through lean consumer modules that call the surface with typed returns, forwarded
 *   option bags, the format / parse result narrowing (`TsvParseError`, `TooDeepError`, the format's
 *   `FormatRefusedError`), the `IgnoreStack` verdict union and loose-root parameters (one
 *   declared type in both engines' packages), the type strip's and the
 *   import records' result narrowing (in the two packages that carry them), plus
 *   `// @ts-expect-error` negatives for what must NOT compile — the parse family, the AST types
 *   and the helper absent from a root that formats, the formatter from `./parse` (an unused
 *   one is itself an error, so the negatives are pinned too) — and the lifecycle `./parse`
 *   re-exports from a wasm root and lacks in the native loader;
 * - every ```ts / ```typescript block of the README the package ships, each as its own
 *   module, and every ```js / ```javascript block under `checkJs`;
 * - under a strict matrix (`strict`, `exactOptionalPropertyTypes`,
 *   `noUncheckedIndexedAccess`, `skipLibCheck: false`, `types: []`), once with
 *   `nodenext` resolution (the `node` condition: a wasm package's `index.d.ts`) and once
 *   with `bundler` (no `node` condition: its `browser.d.ts`).
 *
 * The lib is part of the claim. The wasm packages' entries name the DOM lib's
 * `RequestInfo` / `Response` / `WebAssembly` (their READMEs say so), so they grade under
 * `es2022` + `dom`; the napi loader declares none of those and `./locations` is pure JS
 * with no engine, so both grade under `es2022` alone — which pins that claim too. Each
 * package grades in programs of its own, so one package's lib reference can never
 * satisfy another's declarations.
 *
 * The two defect classes it pins: a declaration needing a lib the consumer did not ask for
 * (TS2550 — `IgnoreStack`'s `[Symbol.dispose]` without the `esnext.disposable` reference
 * `patch_npm_package.ts` prepends), and a name lost to star-export ambiguation between
 * `tsv_ast.d.ts` and `locations.d.ts` (TS2308) — pinned from both sides: `./parse` re-exports
 * `Position` / `SourceLocation`, and `./locations` must not.
 *
 * A README block that only compiles under Node — it imports `node:` builtins or the
 * Node-only `wasm_module` — carries a `<!-- typecheck: node -->` line immediately above
 * its fence, and grades under `nodenext` with `@types/node` (from `benches/js`) instead
 * of both resolutions. That is the one marker; any other `typecheck:` comment is an error.
 *
 * Usage: `node scripts/roots/typecheck_packages.ts [format|parse|all|napi]...` — no arguments
 * grades every staged package (a package that is not staged is skipped, and nothing staged
 * fails); named packages are exactly the set graded, each required. A stale staging is
 * refused as the package suites refuse it (`check_staged_freshness.ts`, the same
 * `BENCH_STALE_OK=1` override). TypeScript and `@types/node` come from
 * `benches/js/node_modules` (`npm run bench:install`; `scripts/typecheck_install.ts`); their
 * absence fails the run. Every failure exits 1.
 *
 * Reach: the checkout read-only, for the staged packages and the install; a temp directory,
 * the consumer project; and the TypeScript the root loads from the install, which reads the
 * consumer project and the install itself (`TypecheckPackagesDeps`, built by
 * `scripts/roots/typecheck_packages.ts`).
 *
 * @module
 */

import { dirname, join } from 'node:path';

import type { FsDir, FsReadDir } from '@fuzdev/gro/fs.ts';

import {
	NAPI_LOADER_DIR,
	napi_loader_checks,
	type StagedCheck,
	staged_freshness_report,
	wasm_package_checks,
	wasm_package_dir
} from './check_staged_freshness.ts';
import { copy_between } from './handle_copy.ts';
import { handle_source_tree } from './handle_source_tree.ts';
import { TYPECHECK_INSTALL, TYPES_ROOT, TYPESCRIPT_MODULE } from './typecheck_install.ts';

/** What `run_typecheck_packages` reaches. */
export interface TypecheckPackagesDeps {
	/** The checkout: the staged packages and the `benches/js` install are read beneath it. */
	checkout: FsReadDir;
	/** Makes the consumer project, a fresh directory removed when the run ends. */
	temp_dir: () => Promise<FsDir & AsyncDisposable>;
	/** Loads TypeScript from `path`, checkout-relative, once the install is seen there. */
	load_typescript: (path: string) => TypeScriptApi;
	/** `BENCH_STALE_OK=1`: a stale staging warns instead of failing the run. */
	stale_ok: boolean;
	print: (line: string) => void;
	print_error: (line: string) => void;
}

type PackageKey = 'format' | 'parse' | 'all' | 'napi';

/** One staged package and what its declarations promise. */
interface PackageSpec {
	key: PackageKey;
	name: string;
	/** Repo-relative staging directory. */
	dir: string;
	/** `wasm` entries declare the WASM lifecycle and need the DOM lib; `napi` neither. */
	engine: 'wasm' | 'napi';
	format: boolean;
	parse: boolean;
	/** Whether it carries the type strip — the umbrella and the native loader alone. */
	strip: boolean;
	/** Whether it carries the import records — the same two. */
	imports: boolean;
	/** The command that restages it. */
	rebuild: string;
	/** The freshness checks that date the staging, its README included. */
	checks: Array<StagedCheck>;
}

/** The staged README is graded too, so it is dated against its source. */
const readme_check = (key: PackageKey, dir: string, source: string, rebuild: string) => ({
	label: `staged README (${key})`,
	staged: `${dir}/README.md`,
	crates: [],
	files: [source],
	rebuild
});

const wasm_package = (variant: 'format' | 'parse' | 'all', name: string): PackageSpec => {
	const dir = wasm_package_dir(variant);
	const rebuild = `npm run build:npm:${variant}`;
	return {
		key: variant,
		name,
		dir,
		engine: 'wasm',
		format: variant !== 'parse',
		parse: variant !== 'format',
		strip: variant === 'all',
		imports: variant === 'all',
		rebuild,
		checks: [
			...wasm_package_checks(variant),
			readme_check(variant, dir, `crates/tsv_wasm/README_${variant}.md`, rebuild)
		]
	};
};

const NAPI_REBUILD = 'npm run build:napi:packages';

const PACKAGES: Record<PackageKey, PackageSpec> = {
	format: wasm_package('format', '@fuzdev/tsv-format-wasm'),
	parse: wasm_package('parse', '@fuzdev/tsv-parse-wasm'),
	all: wasm_package('all', '@fuzdev/tsv-wasm'),
	napi: {
		key: 'napi',
		name: '@fuzdev/tsv',
		dir: NAPI_LOADER_DIR,
		engine: 'napi',
		format: true,
		parse: true,
		strip: true,
		imports: true,
		rebuild: NAPI_REBUILD,
		checks: [
			...napi_loader_checks(),
			readme_check('napi', NAPI_LOADER_DIR, 'crates/tsv_napi/npm/README.md', NAPI_REBUILD)
		]
	}
};

// -- consumer modules ---------------------------------------------------------

type Resolution = 'nodenext' | 'bundler';

/** One module of the consumer project and the programs that grade it. */
interface ConsumerFile {
	/** The package it imports — each package grades in programs of its own. */
	package: PackageSpec;
	/** Consumer-relative path. */
	path: string;
	content: string;
	resolutions: ReadonlyArray<Resolution>;
	dom: boolean;
	/** Adds `@types/node` (a README block marked `<!-- typecheck: node -->`). */
	node_types: boolean;
}

const BOTH: ReadonlyArray<Resolution> = ['nodenext', 'bundler'];

/** Type equality, so a declaration that degrades to `any` fails where an assignment
 * would still pass. */
const EXACT = `type Exact<A, B> =
	(<T>() => T extends A ? 1 : 2) extends <T>() => T extends B ? 1 : 2 ? true : false;`;

/** The format family, over the package root: the result narrows on `ok`, the error on
 * `kind`. */
const format_module = (pkg: PackageSpec): string => `
import {format_css, format_svelte, format_typescript, IgnoreStack} from '${pkg.name}';
import type {
	FormatError,
	CssFormatOptions,
	SvelteFormatOptions,
	FormatRefusedError,
	FormatResult,
	TooDeepError,
	TsvError,
	TsvParseError,
	TypeScriptFormatOptions
} from '${pkg.name}';

${EXACT}

const returns: [
	Exact<ReturnType<typeof format_svelte>, FormatResult>,
	Exact<ReturnType<typeof format_typescript>, FormatResult<TsvParseError | TooDeepError>>,
	Exact<ReturnType<typeof format_css>, FormatResult<TsvParseError | TooDeepError>>,
	Exact<TsvParseError['start'], number>,
	Exact<TsvParseError['end'], number>,
	Exact<TsvParseError['frame'], string>,
	Exact<TsvParseError['loc'], {start: {line: number; column: number}; end: {line: number; column: number}}>,
	Exact<FormatRefusedError['loc'], {start: {line: number; column: number}; end: {line: number; column: number}}>,
	Exact<FormatError['kind'], 'parse' | 'too_deep' | 'refused'>,
	Exact<TooDeepError['kind'], 'too_deep'>,
	Exact<ReturnType<IgnoreStack['classify_dir']>, 'descend' | 'prune' | 'prune_warn'>
] = [true, true, true, true, true, true, true, true, true, true, true];

const result = format_svelte('<p>x</p>');
// @ts-expect-error the code is there only once \`ok\` says so
void result.code;
const formatted: string = result.ok ? result.code : '';
const typescript_options: TypeScriptFormatOptions = {sourceType: 'script', dialect: 'js'};
const script = format_typescript('let a', typescript_options);
// one bag forwarded to every formatter spells the TypeScript-only key as undefined
const forwarded: CssFormatOptions = {sourceType: undefined, dialect: undefined};
const css = format_css('a {}', forwarded);
const svelte_options: SvelteFormatOptions = forwarded;
format_svelte('<p>x</p>', svelte_options);
format_typescript('let a', forwarded);
// @ts-expect-error the source type is TypeScript-only
format_css('a {}', {sourceType: 'module'});
// @ts-expect-error the dialect is TypeScript-only
format_svelte('<p>x</p>', {dialect: 'ts'});
// @ts-expect-error a dialect is 'js' or 'ts'
format_typescript('let a', {dialect: 'jsx'});
// @ts-expect-error an unknown option key
format_svelte('<p>x</p>', {sourceTyp: undefined});
const failed = format_svelte('<p>{x y}</p>');
if (!failed.ok) {
	const error: FormatError = failed.error;
	if (error.kind === 'refused') {
		const refusal: FormatRefusedError = error;
		void refusal;
	} else if (error.kind === 'too_deep') {
		const deep: TooDeepError = error;
		void deep;
	}
	const {start, end, loc}: {start: number; end: number; loc: {start: {line: number; column: number}; end: {line: number; column: number}}} = error;
	const message: string = error.message;
	const frame: string = error.frame;
	// every kind is a TsvError
	const base: TsvError = error;
	void [start, end, loc, message, frame, base];
}
// only format_svelte refuses a source that parses
const failed_typescript = format_typescript('const = ;');
if (!failed_typescript.ok) {
	const error: TsvParseError | TooDeepError = failed_typescript.error;
	const any_format: FormatError = failed_typescript.error;
	// @ts-expect-error format_typescript never returns a refusal
	const refusal: FormatRefusedError = failed_typescript.error;
	void [error, any_format, refusal];
}

${pkg.engine === 'wasm' ? 'using stack = new IgnoreStack();' : 'const stack = new IgnoreStack();'}
stack.push_gitignore('', 'build/\\n');
const verdict: 'descend' | 'prune' | 'prune_warn' = stack.classify_dir('build', true);
const warning: string | undefined = stack.shadow_warning('src');
// a loose root is declared alike in both packages: a display path, or \`null\` / omitted for none
const loose_roots: [
	Exact<Parameters<IgnoreStack['path_shadow_warning']>[1], string | null | undefined>,
	Exact<Parameters<IgnoreStack['shadow_warning']>[1], string | null | undefined>,
	Exact<Parameters<IgnoreStack['excluded_argument_warning']>[3], string | null | undefined>
] = [true, true, true];
void [returns, formatted, script, css, verdict, warning, loose_roots];
`;

/** The parse family and the locator, over the entry `specifier` names: every parse-capable
 * package's `./parse`, and the parse-only package's root too. */
const parse_module = (specifier: string): string => `
import {
	create_locator,
	parse_css,
	parse_svelte,
	parse_typescript,
	reconstruct_locations
} from '${specifier}';
import type {
	CssParseOptions,
	SvelteParseOptions,
	ParseResult,
	Position,
	Program,
	Root,
	SourceLocation,
	StyleSheetFile,
	TooDeepError,
	TsvParseError,
	TypeScriptParseOptions
} from '${specifier}';

${EXACT}

const returns: [
	Exact<ReturnType<typeof parse_svelte>, ParseResult<Root>>,
	Exact<ReturnType<typeof parse_typescript>, ParseResult<Program>>,
	Exact<ReturnType<typeof parse_css>, ParseResult<StyleSheetFile>>,
	Exact<TsvParseError['kind'], 'parse'>,
	Exact<TsvParseError['start'], number>,
	Exact<TsvParseError['loc'], {start: {line: number; column: number}; end: {line: number; column: number}}>
] = [true, true, true, true, true, true];
const typescript_options: TypeScriptParseOptions = {sourceType: 'script', dialect: 'js', locations: true};
const parsed = parse_svelte('<p>x</p>', {locations: true});
// @ts-expect-error the tree is there only once \`ok\` says so
void parsed.ast;
if (!parsed.ok) throw new Error(parsed.error.message);
const root: Root = parsed.ast;
const program_result = parse_typescript('let a', typescript_options);
if (!program_result.ok) throw new Error(program_result.error.message);
const program: Program = program_result.ast;
const sheet_result = parse_css('a {}');
if (!sheet_result.ok) throw new Error(sheet_result.error.message);
const sheet: StyleSheetFile = sheet_result.ast;
// one bag forwarded to every parser spells the TypeScript-only key as undefined
const forwarded: SvelteParseOptions = {sourceType: undefined, dialect: undefined, locations: true};
parse_svelte('<p>x</p>', forwarded);
const css_options: CssParseOptions = forwarded;
parse_css('a {}', css_options);
parse_typescript('let a', forwarded);
// the span-only wire is the tree, stringified
const wire: string = JSON.stringify(program);
// @ts-expect-error the source type is TypeScript-only
parse_svelte('<p>x</p>', {sourceType: 'module'});
// @ts-expect-error the dialect is TypeScript-only
parse_css('a {}', {dialect: 'js'});
// @ts-expect-error an unknown option key
parse_typescript('let a', {locatons: true});
const failed = parse_css('a {');
if (!failed.ok) {
	const error: TsvParseError | TooDeepError = failed.error;
	if (error.kind === 'too_deep') {
		const deep: TooDeepError = error;
		void deep;
	} else {
		const syntax: TsvParseError = error;
		void syntax;
	}
	const {start, loc}: {start: number; loc: {start: {line: number; column: number}; end: {line: number; column: number}}} = error;
	// the error's span is a node's to the locator
	const located: SourceLocation | null = create_locator('a {', {language: 'css'}).loc_of(error);
	void [start, loc, located];
}

const locator = create_locator('let a', {language: 'typescript'});
const position: Position = locator.position_at(0);
const location: SourceLocation | null = locator.loc_of(program.body[0]);
const loc_of_returns: Exact<ReturnType<typeof locator.loc_of>, SourceLocation | null> = true;
const again: Program = locator.reconstruct(program);
const same: StyleSheetFile = reconstruct_locations('a {}', sheet);
// @ts-expect-error the source comes first, then the tree
reconstruct_locations(sheet, 'a {}');
void [returns, root, wire, position, location, loc_of_returns, again, same];
`;

/** The type strip, over the package root: the result narrows on `ok`, the error on
 * `kind`, and the bag names either goal. */
const strip_module = (pkg: PackageSpec): string => `
import {strip_typescript} from '${pkg.name}';
import type {
	StripError,
	StripOptions,
	StripResult,
	StripRefusedError,
	StripRefusedConstruct,
	TooDeepError,
	TsvError
} from '${pkg.name}';

${EXACT}

const returns: Exact<ReturnType<typeof strip_typescript>, StripResult> = true;
const options: StripOptions = {sourceType: 'module'};
const result = strip_typescript('let x: T = 1;', options);
// one bag forwarded from a caller holding no source type
strip_typescript('let x: T = 1;', {sourceType: undefined});
// a named goal is exact; 'script' reads a sloppy script with no module attempt first
strip_typescript('var await = 1', {sourceType: 'script'});
// @ts-expect-error a goal is 'script' or 'module'
strip_typescript('let x', {sourceType: 'sloppy'});
// @ts-expect-error an unknown option key
strip_typescript('let x', {locations: true});
// @ts-expect-error a JS file has no types to strip, so the strip names no dialect
strip_typescript('let x', {dialect: 'js'});
// @ts-expect-error the code is there only once \`ok\` says so
void result.code;
let construct: StripRefusedConstruct | undefined;
if (result.ok) {
	const code: string = result.code;
	void code;
} else {
	const error: StripError = result.error;
	// @ts-expect-error a parse error names no construct: narrow on \`kind\` first
	void error.construct;
	if (error.kind === 'refused') {
		const refusal: StripRefusedError = error;
		const base: TsvError = refusal;
		void base;
		construct = refusal.construct;
		const span: [number, number, number] = [refusal.start, refusal.end, refusal.loc.end.column];
		void span;
	} else if (error.kind === 'too_deep') {
		const deep: TooDeepError = error;
		void deep;
	} else {
		const point: {line: number; column: number} = error.loc.start;
		void [error.start, error.frame, point];
	}
}
const kinds: Exact<
	StripRefusedConstruct,
	| 'enum'
	| 'value_namespace'
	| 'parameter_property'
	| 'import_equals'
	| 'export_equals'
	| 'type_assertion'
	| 'assertion_grouping'
	| 'abstract_class_body'
> = true;
void [returns, construct, kinds];
`;

/** The import records, over the package root: the result narrows on `ok`, a record's
 * nullable fields on their own checks, and only TypeScript's bag names a goal. */
const imports_module = (pkg: PackageSpec): string => `
import {parse_imports_svelte, parse_imports_typescript} from '${pkg.name}';
import type {
	ImportRecord,
	ImportRecordKind,
	ImportRecordSpecifier,
	SvelteImportsOptions,
	ImportsResult,
	TooDeepError,
	TsvParseError,
	TypeScriptImportsOptions
} from '${pkg.name}';

${EXACT}

const returns: Exact<ReturnType<typeof parse_imports_typescript>, ImportsResult> = true;
const svelte_returns: Exact<ReturnType<typeof parse_imports_svelte>, ImportsResult> = true;
const options: TypeScriptImportsOptions = {sourceType: 'module', dialect: 'js'};
const result = parse_imports_typescript("import a from './a';", options);
// one bag forwarded from a caller holding no source type, on either language
const forwarded: SvelteImportsOptions = {sourceType: undefined, dialect: undefined};
parse_imports_svelte('<script>import a from "./a";</script>', forwarded);
parse_imports_typescript('import(a)', {sourceType: undefined});
// @ts-expect-error a goal is 'script' or 'module'
parse_imports_typescript('x', {sourceType: 'sloppy'});
// @ts-expect-error Svelte names no goal
parse_imports_svelte('<p>x</p>', {sourceType: 'module'});
// @ts-expect-error nor a dialect
parse_imports_svelte('<p>x</p>', {dialect: 'js'});
// @ts-expect-error an unknown option key
parse_imports_typescript('x', {locations: true});
// @ts-expect-error the records are there only once \`ok\` says so
void result.records;
let specifiers: Array<string> = [];
if (result.ok) {
	const has_module_syntax: boolean = result.hasModuleSyntax;
	const records: Array<ImportRecord> = result.records;
	for (const record of records) {
		// @ts-expect-error a computed dynamic import has no specifier: check it first
		void record.specifier.value;
		const specifier: ImportRecordSpecifier | null = record.specifier;
		if (specifier !== null) specifiers = [...specifiers, specifier.value];
		const span: [number, number] = [record.start, record.end];
		const attributes: [number, number] | null =
			record.attributes && [record.attributes.start, record.attributes.end];
		void [span, attributes, record.typeOnly === 'specifiers', record.phase === 'defer'];
	}
	void has_module_syntax;
} else {
	const error: TsvParseError | TooDeepError = result.error;
	void [error.start, error.frame, error.loc.start.line];
}
const kinds: Exact<ImportRecordKind, 'static' | 're_export' | 'dynamic' | 'import_equals'> = true;
const type_only: Exact<ImportRecord['typeOnly'], 'statement' | 'specifiers' | null> = true;
const phase: Exact<ImportRecord['phase'], 'source' | 'defer' | null> = true;
void [returns, svelte_returns, specifiers, kinds, type_only, phase];
`;

/** `./locations` alone: the helper with no engine, graded without the DOM lib. */
const locations_module = (pkg: PackageSpec): string => `
import {create_locator, reconstruct_locations} from '${pkg.name}/locations';
import type {LocationLanguage, Locator, LocatorOptions} from '${pkg.name}/locations';
// @ts-expect-error Position is tsv_ast.d.ts's; exported here too, ./parse's star exports clash (TS2308)
import type {Position} from '${pkg.name}/locations';
// @ts-expect-error the subpath is the helper alone, no engine
import {parse_css} from '${pkg.name}/locations';

const language: LocationLanguage = 'svelte';
const options: LocatorOptions = {language};
const locator: Locator = create_locator('<p>x</p>', options);
const line: number = locator.position_at(0).line;
reconstruct_locations('<p>x</p>', {type: 'Root', start: 0, end: 8}, {language: undefined});
// @ts-expect-error the language is required: it picks the line rule
create_locator('a', {});
void [line, parse_css];
`;

/** `./worker`: the lazy entry a worker initializes from a handed module. */
const worker_module = (pkg: PackageSpec): string => `
import {${pkg.format ? 'format_css' : 'parse_css'}, init, init_sync} from '${pkg.name}/worker';
// @ts-expect-error the lazy entry compiles nothing, so it has no wasm_module
import {wasm_module} from '${pkg.name}/worker';

await init();
init_sync({module: new WebAssembly.Module(new Uint8Array(0))});
${pkg.format ? 'format_css' : 'parse_css'}('a {}');
void wasm_module;
`;

/** The root's lifecycle, per condition: `node` lands on the auto-init entry that exports
 * `wasm_module`, every other condition on the lazy one that does not. */
const entry_module = (pkg: PackageSpec, resolution: Resolution): string =>
	resolution === 'nodenext'
		? `
import {init, init_sync, reinstantiate, wasm_module} from '${pkg.name}';
import {init_sync as init_worker} from '${pkg.name}/worker';

${EXACT}

const module: Exact<typeof wasm_module, WebAssembly.Module> = true;
await init();
init_sync({module: wasm_module});
init_worker({module: wasm_module});
reinstantiate();
void module;
`
		: `
import {init, reinstantiate} from '${pkg.name}';
// @ts-expect-error the browser entry compiles nothing until init(), so it has no wasm_module
import {wasm_module} from '${pkg.name}';

await init();
reinstantiate();
void wasm_module;
`;

/** The lifecycle on `./parse`: a wasm package's re-exports its root's (less `wasm_module`, the
 * Node root's alone, since one `parse.d.ts` types both conditions), so a parse-only consumer
 * imports from one path; the native `./parse` has none of it, as its root has none. */
const parse_lifecycle_module = (pkg: PackageSpec): string =>
	pkg.engine === 'wasm'
		? `
import {init, init_sync, parse_css, reinstantiate} from '${pkg.name}/parse';
import {init as root_init} from '${pkg.name}';
// @ts-expect-error \`./parse\` types both conditions, and only the Node root compiles a module
import {wasm_module} from '${pkg.name}/parse';

${EXACT}

const same: Exact<typeof init, typeof root_init> = true;
await init();
init_sync({module: new WebAssembly.Module(new Uint8Array(0))});
reinstantiate();
parse_css('a {}');
void [same, wasm_module];
`
		: `
// @ts-expect-error a native engine has no lifecycle, on \`./parse\` as at the root
import {init} from '${pkg.name}/parse';
// @ts-expect-error a native engine has no lifecycle, on \`./parse\` as at the root
import {reinstantiate} from '${pkg.name}/parse';
void [init, reinstantiate];
`;

/** What a family-less package must not export. */
const absent_module = (pkg: PackageSpec): string => {
	const lines: Array<string> = [];
	if (!pkg.parse) {
		lines.push(
			'// @ts-expect-error the format-only package has no parser',
			`import {parse_css} from '${pkg.name}';`,
			'// @ts-expect-error the format-only package has no ./locations subpath',
			`import {create_locator} from '${pkg.name}/locations';`,
			'void [parse_css, create_locator];'
		);
	}
	if (!pkg.format) {
		lines.push(
			'// @ts-expect-error the parse-only package has no formatter',
			`import {format_css} from '${pkg.name}';`,
			'// @ts-expect-error the parse-only package ships no format option types',
			`import type {SvelteFormatOptions} from '${pkg.name}';`,
			'void format_css;'
		);
	}
	if (!pkg.strip) {
		lines.push(
			'// @ts-expect-error only the umbrella and the native loader carry the strip',
			`import {strip_typescript} from '${pkg.name}';`,
			'// @ts-expect-error nor its types',
			`import type {StripResult} from '${pkg.name}';`,
			'void strip_typescript;'
		);
	}
	if (!pkg.imports) {
		lines.push(
			'// @ts-expect-error only the umbrella and the native loader carry the import records',
			`import {parse_imports_typescript} from '${pkg.name}';`,
			'// @ts-expect-error nor their types',
			`import type {ImportsResult} from '${pkg.name}';`,
			'void parse_imports_typescript;'
		);
	}
	if (pkg.parse && pkg.format) {
		lines.push(
			"// @ts-expect-error the parse family is the ./parse entry's, not the root's",
			`import {parse_css} from '${pkg.name}';`,
			'// @ts-expect-error and so are the AST types',
			`import type {Program} from '${pkg.name}';`,
			'// @ts-expect-error and the reconstruction helper',
			`import {create_locator} from '${pkg.name}';`,
			'// @ts-expect-error the ./parse entry carries no formatter',
			`import {format_css} from '${pkg.name}/parse';`,
			'void [parse_css, create_locator, format_css];'
		);
	}
	if (pkg.engine === 'napi') {
		lines.push(
			'// @ts-expect-error the native loader has no WASM lifecycle',
			`import {init} from '${pkg.name}';`,
			'void init;'
		);
	}
	return lines.length === 0 ? '' : `\n${lines.join('\n')}\n`;
};

/** A fenced TypeScript or JS block of a README, with the line its fence opens on. */
export interface ReadmeBlock {
	line: number;
	lang: 'ts' | 'js';
	code: string;
	node: boolean;
}

const MARKER_RE = /^<!--\s*typecheck:\s*(.*?)\s*-->$/;
/** A fence line and its info string's first word (empty for a bare fence). */
const FENCE_RE = /^```\s*([^\s`]*)/;
const FENCE_LANGS: Record<string, 'ts' | 'js'> = {
	ts: 'ts',
	typescript: 'ts',
	js: 'js',
	javascript: 'js'
};
const graded_lang = (line: string | undefined): 'ts' | 'js' | undefined => {
	const info = FENCE_RE.exec(line ?? '')?.[1];
	return info === undefined ? undefined : FENCE_LANGS[info];
};

/**
 * The ```ts / ```typescript / ```js / ```javascript blocks of a README, each flagged when
 * a `<!-- typecheck: node -->` line sits immediately above its fence. A fence opens on any
 * info string (a language word plus whatever follows it) and closes on a bare fence.
 *
 * @throws Error on a `typecheck:` marker with any other value, one not immediately
 *   followed by a graded fence — either would otherwise grade nothing silently — or an
 *   unclosed fence
 */
export function readme_blocks(markdown: string, label: string): Array<ReadmeBlock> {
	const lines = markdown.split('\n');
	const blocks: Array<ReadmeBlock> = [];
	for (let i = 0; i < lines.length; i++) {
		const line = lines[i]!;
		const marked = MARKER_RE.exec(line.trim());
		if (marked) {
			if (marked[1] !== 'node') {
				throw new Error(`${label}:${i + 1}: unknown marker '${line.trim()}' (only 'node')`);
			}
			if (graded_lang(lines[i + 1]) === undefined) {
				throw new Error(
					`${label}:${i + 1}: marker not immediately followed by a TypeScript or JS fence`
				);
			}
			continue;
		}
		if (!FENCE_RE.test(line)) continue;
		const close = lines.findIndex((l, j) => j > i && /^```\s*$/.test(l));
		if (close === -1) throw new Error(`${label}:${i + 1}: unclosed fence`);
		const lang = graded_lang(line);
		if (lang) {
			blocks.push({
				line: i + 1,
				lang,
				code: lines.slice(i + 1, close).join('\n'),
				node: i > 0 && MARKER_RE.test(lines[i - 1]!.trim())
			});
		}
		i = close;
	}
	return blocks;
}

/** Where a consumer module grades: both resolutions by default; the package's lib. */
interface AddOptions {
	resolutions?: ReadonlyArray<Resolution>;
	/** `false` grades without the DOM lib even for a wasm package. */
	dom?: boolean;
	node_types?: boolean;
	extension?: 'ts' | 'js';
}

/** Every consumer module for one package, its README blocks included. */
function consumer_files(pkg: PackageSpec, readme: string): Array<ConsumerFile> {
	const files: Array<ConsumerFile> = [];
	const add = (name: string, content: string, options: AddOptions = {}): void => {
		if (content === '') return;
		files.push({
			package: pkg,
			path: `${pkg.key}/${name}.${options.extension ?? 'ts'}`,
			content,
			resolutions: options.resolutions ?? BOTH,
			dom: options.dom ?? pkg.engine === 'wasm',
			node_types: options.node_types ?? false
		});
	};
	if (pkg.format) add('format', format_module(pkg));
	if (pkg.parse) {
		add('parse', parse_module(`${pkg.name}/parse`));
		// the parse-only package keeps the family at its root as well
		if (!pkg.format) add('parse_root', parse_module(pkg.name));
		add('locations', locations_module(pkg), { dom: false });
		add('parse_lifecycle', parse_lifecycle_module(pkg));
	}
	if (pkg.strip) add('strip', strip_module(pkg));
	if (pkg.imports) add('imports', imports_module(pkg));
	if (pkg.engine === 'wasm') {
		add('worker', worker_module(pkg));
		add('entry_node', entry_module(pkg, 'nodenext'), { resolutions: ['nodenext'] });
		add('entry_bundler', entry_module(pkg, 'bundler'), { resolutions: ['bundler'] });
	}
	add('absent', absent_module(pkg));
	for (const block of readme_blocks(readme, `${pkg.dir}/README.md`)) {
		// `export {}` makes every block its own module, whatever it declares
		add(`readme_line_${block.line}`, `${block.code}\nexport {};\n`, {
			extension: block.lang,
			...(block.node ? { resolutions: ['nodenext'], node_types: true } : {})
		});
	}
	return files;
}

// -- staging ------------------------------------------------------------------

/** Every `types` target an `exports` map names, at any condition depth. */
function export_types(exports: unknown): Set<string> {
	const found = new Set<string>();
	const walk = (node: unknown): void => {
		if (node === null || typeof node !== 'object') return;
		for (const [key, value] of Object.entries(node)) {
			if (key === 'types' && typeof value === 'string') found.add(value);
			else walk(value);
		}
	};
	walk(exports);
	if (found.size === 0) throw new Error('the exports map names no types');
	return found;
}

/**
 * Install each package into the consumer's `node_modules` as npm would — `package.json`
 * plus the `files` it declares — and write the consumer modules beside it.
 *
 * @returns the consumer modules, and every declaration file the packages' `exports` maps
 *   name (consumer-relative) — the entry points a consumer's compiler starts from, which
 *   the grading must load at least once
 * @throws Error naming the file and the restage command when a staging lacks a file its
 *   `files` declares
 */
async function stage_consumer(
	checkout: FsReadDir,
	consumer: FsDir,
	packages: ReadonlyArray<PackageSpec>
): Promise<{ files: Array<ConsumerFile>; declarations: Array<string> }> {
	await consumer.write(
		'package.json',
		JSON.stringify({ private: true, type: 'module' }, null, '\t') + '\n'
	);
	const files: Array<ConsumerFile> = [];
	const declarations: Array<string> = [];
	for (const pkg of packages) {
		const manifest = JSON.parse(await checkout.read_text(`${pkg.dir}/package.json`)) as {
			files?: Array<string>;
			exports?: unknown;
		};
		if (!manifest.files) throw new Error(`${pkg.dir}/package.json declares no files`);
		const installed = join('node_modules', pkg.name);
		await consumer.mkdir(installed, { recursive: true });
		for (const file of ['package.json', ...manifest.files]) {
			if (!(await checkout.exists(`${pkg.dir}/${file}`))) {
				throw new Error(
					`${pkg.name}: the staging lacks ${pkg.dir}/${file}, which its files list declares — restage: ${pkg.rebuild}`
				);
			}
			await copy_between(checkout, `${pkg.dir}/${file}`, consumer, `${installed}/${file}`);
		}
		for (const types of export_types(manifest.exports)) {
			declarations.push(join(installed, types));
		}
		const readme = await checkout.read_text(`${pkg.dir}/README.md`);
		files.push(...consumer_files(pkg, readme));
	}
	for (const file of files) {
		await consumer.mkdir(dirname(file.path), { recursive: true });
		await consumer.write(file.path, file.content);
	}
	return { files, declarations };
}

// -- grading ------------------------------------------------------------------

/** The slice of the TypeScript compiler API this uses — typed here because the module is
 * loaded at runtime from `benches/js/node_modules`, which no checker of the scripts sees. */
export interface TypeScriptApi {
	version: string;
	convertCompilerOptionsFromJson(
		json: Record<string, unknown>,
		base_path: string
	): { options: unknown; errors: ReadonlyArray<unknown> };
	createProgram(root_names: ReadonlyArray<string>, options: unknown): TypeScriptProgram;
	getPreEmitDiagnostics(program: TypeScriptProgram): ReadonlyArray<unknown>;
	formatDiagnostics(diagnostics: ReadonlyArray<unknown>, host: unknown): string;
}

export interface TypeScriptProgram {
	getSourceFiles(): ReadonlyArray<{ fileName: string }>;
}

/** One compiler configuration of the matrix. */
interface ProgramKey {
	resolution: Resolution;
	dom: boolean;
	node_types: boolean;
}

const key_label = (key: ProgramKey): string =>
	`${key.resolution} · es2022${key.dom ? '+dom' : ''}${key.node_types ? ' · @types/node' : ''}`;

const compiler_options = (key: ProgramKey, types_root: string): Record<string, unknown> => ({
	strict: true,
	exactOptionalPropertyTypes: true,
	noUncheckedIndexedAccess: true,
	skipLibCheck: false,
	// the README's JS blocks, under the same strictness
	allowJs: true,
	checkJs: true,
	// a JS reader's catch binding is `any`; no declaration's typing reads this
	useUnknownInCatchVariables: false,
	noEmit: true,
	target: 'es2022',
	lib: key.dom ? ['es2022', 'dom'] : ['es2022'],
	...(key.resolution === 'nodenext'
		? { module: 'nodenext', moduleResolution: 'nodenext' }
		: { module: 'esnext', moduleResolution: 'bundler' }),
	...(key.node_types ? { types: ['node'], typeRoots: [types_root] } : { types: [] })
});

/** One graded program's verdict. */
interface ProgramResult {
	label: string;
	files: number;
	/** Formatted diagnostics, empty when clean. */
	diagnostics: string;
	error_count: number;
}

/**
 * Compile every consumer module under each configuration it names, one program per
 * package and configuration, and check that every declaration entry point was loaded by
 * some program — an entry nothing loads would be graded by nothing.
 */
function grade_consumer(
	ts: TypeScriptApi,
	types_root: string,
	consumer_dir: string,
	files: ReadonlyArray<ConsumerFile>,
	declarations: ReadonlyArray<string>
): { results: Array<ProgramResult>; unloaded: Array<string> } {
	const groups = new Map<string, { key: ProgramKey; roots: Array<string> }>();
	for (const file of files) {
		for (const resolution of file.resolutions) {
			const key: ProgramKey = { resolution, dom: file.dom, node_types: file.node_types };
			const label = `${file.package.name} · ${key_label(key)}`;
			let group = groups.get(label);
			if (!group) groups.set(label, (group = { key, roots: [] }));
			group.roots.push(join(consumer_dir, file.path));
		}
	}
	const host = {
		getCanonicalFileName: (f: string) => f,
		getCurrentDirectory: () => consumer_dir,
		getNewLine: () => '\n'
	};
	const loaded = new Set<string>();
	const results: Array<ProgramResult> = [];
	for (const [label, { key, roots }] of groups) {
		const converted = ts.convertCompilerOptionsFromJson(
			compiler_options(key, types_root),
			consumer_dir
		);
		if (converted.errors.length > 0) {
			throw new Error(
				`${label}: invalid compiler options\n${ts.formatDiagnostics(converted.errors, host)}`
			);
		}
		const program = ts.createProgram(roots, converted.options);
		for (const source of program.getSourceFiles()) loaded.add(source.fileName);
		const diagnostics = ts.getPreEmitDiagnostics(program);
		results.push({
			label,
			files: roots.length,
			diagnostics: diagnostics.length === 0 ? '' : ts.formatDiagnostics(diagnostics, host),
			error_count: diagnostics.length
		});
	}
	const unloaded = declarations.filter((d) => !loaded.has(join(consumer_dir, d)));
	return { results, unloaded };
}

// -- main ---------------------------------------------------------------------

/**
 * Type-checks the staged packages (module doc).
 * @param argv - the packages to grade, none for every staged one
 * @returns the exit code: `0` when every program is clean, `1` otherwise
 */
export async function run_typecheck_packages(
	deps: TypecheckPackagesDeps,
	argv: ReadonlyArray<string>
): Promise<number> {
	const { checkout, print, print_error } = deps;
	for (const { what, path } of TYPECHECK_INSTALL) {
		if (!(await checkout.exists(path))) {
			print_error(`✗ ${what} is not installed at ${path} — run \`npm run bench:install\``);
			return 1;
		}
	}
	const ts = deps.load_typescript(TYPESCRIPT_MODULE);

	// which packages to grade: the named ones, or every staged one
	let packages: Array<PackageSpec>;
	if (argv.length > 0) {
		const unknown = argv.filter((arg) => !(arg in PACKAGES));
		if (unknown.length > 0) {
			print_error(`✗ unknown package ${unknown.join(', ')} (expected format, parse, all or napi)`);
			return 1;
		}
		packages = [...new Set(argv)].map((arg) => PACKAGES[arg as PackageKey]);
	} else {
		packages = [];
		for (const pkg of Object.values(PACKAGES)) {
			if (await checkout.exists(`${pkg.dir}/package.json`)) packages.push(pkg);
			else print(`  skip: ${pkg.name} is not staged (${pkg.dir})`);
		}
		if (packages.length === 0) {
			print_error(
				'✗ no package is staged — run `npm run build:packages` and/or `npm run build:napi:packages`'
			);
			return 1;
		}
	}

	// a named package that is not staged fails here too: a missing staged file is fatal
	const freshness = await staged_freshness_report(
		packages.flatMap((pkg) => pkg.checks),
		{ tree: handle_source_tree(checkout), stale_ok: deps.stale_ok }
	);
	if (freshness !== undefined) {
		print_error(freshness.message);
		if (freshness.fatal) return 1;
	}
	print(`Type-checking the staged packages' declarations with TypeScript ${ts.version}`);
	const names = packages.map((p) => p.name).join(', ');
	if (!(await grade(deps, ts, packages))) {
		print_error(`\n✗ ${names}: declarations do not type-check`);
		return 1;
	}
	print(`\n✓ ${names}: declarations type-check`);
	return 0;
}

/** Stage, grade and report; true when every program is clean. */
async function grade(
	deps: TypecheckPackagesDeps,
	ts: TypeScriptApi,
	packages: ReadonlyArray<PackageSpec>
): Promise<boolean> {
	const { print, print_error } = deps;
	// the handle's path is the real one, so the compiler's file names match what this reads back
	await using consumer = await deps.temp_dir();
	try {
		const { files, declarations } = await stage_consumer(deps.checkout, consumer, packages);
		const { results, unloaded } = grade_consumer(
			ts,
			join(deps.checkout.path, TYPES_ROOT),
			consumer.path,
			files,
			declarations
		);
		let clean = true;
		for (const result of results) {
			if (result.error_count === 0) {
				print(`  PASS: ${result.label} (${result.files} modules)`);
			} else {
				clean = false;
				print_error(`  FAIL: ${result.label} — ${result.error_count} diagnostics`);
				print_error(result.diagnostics.replace(/^/gm, '    '));
			}
		}
		if (unloaded.length > 0) {
			clean = false;
			print_error(
				`  FAIL: declaration entry points no program loaded:\n    ${unloaded.join('\n    ')}`
			);
		}
		return clean;
	} catch (error) {
		print_error(`  FAIL: ${error instanceof Error ? error.message : String(error)}`);
		return false;
	}
}
