# @fuzdev/tsv

> native formatter and parser for Svelte, TypeScript, and CSS, a TypeScript type stripper, and an import-records parser (N-API)

Rust-based formatter + parser + type stripper + import lister as a prebuilt native addon for Node.js and Bun. A near-Prettier formatter that tracks **Prettier** + **prettier-plugin-svelte** closely (documented divergences), and a parser whose AST is compatible with Svelte's parser + acorn + acorn-typescript (and `parseCss`).

The API mirrors [`@fuzdev/tsv-wasm`](https://www.npmjs.com/package/@fuzdev/tsv-wasm) entry for entry (the root and `./parse`) and export for export — same names, same options, same errors — minus the WASM lifecycle (`init`, `init_sync`, `wasm_module`, `reinstantiate`, the `./worker` subpath) and `IgnoreStack`'s `free()` / `[Symbol.dispose]()`, so the two are drop-in swaps: this package is the fast native path; the WASM one runs everywhere (browsers included) and is the fallback for platforms without a prebuilt binding.

Docs and benchmarks: [tsv.fuz.dev](https://tsv.fuz.dev/). Source and conformance notes: [github.com/fuzdev/tsv](https://github.com/fuzdev/tsv).

## Install

```bash
npm i @fuzdev/tsv
```

Requires Node.js 22+ or Bun.

The right platform binary installs automatically (per-platform `optionalDependencies`). Prebuilt platforms:

- `linux-x64-gnu`, `linux-arm64-gnu`, `linux-x64-musl` (Alpine)
- `darwin-arm64`, `darwin-x64`
- `win32-x64`

On any other platform the import throws with a pointer at `@fuzdev/tsv-wasm`.

This package and its platform package are one release's two halves, pinned to each other exactly. If an override, a lockfile, or a hand install pairs two releases anyway, the import throws naming both versions — reinstall so they match.

The same native `tsv` CLI binary is also attached to each [GitHub Release](https://github.com/fuzdev/tsv/releases) (one per platform above, with a `SHA512SUMS` for `sha512sum -c`; every asset carries a build provenance attestation: `gh attestation verify <file> -R fuzdev/tsv`) for use without npm.

## CLI

```bash
npx @fuzdev/tsv format src        # format .ts/.mts/.cts/.js/.mjs/.cjs/.svelte/.css in place, recursively
npx @fuzdev/tsv format --check .  # CI: exit 1 if anything would change
npx @fuzdev/tsv format --list .   # list the in-scope files, format nothing
npx @fuzdev/tsv parse file.svelte # JSON AST to stdout (--pretty to indent)
npx @fuzdev/tsv strip file.ts     # TypeScript to JS on stdout, every position kept
```

Installed (`npm i -D @fuzdev/tsv`), the bin is `tsv` — and here it is the **real native CLI**: the platform package ships tsv's Rust binary beside the addon, and the bin execs it directly (the esbuild/biome shape).

Directories recurse over the JS/TS family (`.ts`/`.mts`/`.cts`/`.js`/`.mjs`/`.cjs`), `.svelte`, and `.css` with gitignore-aware discovery:

- **Inside a git repo** it honors `.gitignore`, then `.formatignore` — both hierarchical, like git — plus `.prettierignore` as a drop-in fallback, read in any directory that has no `.formatignore` of its own (a sibling `.formatignore` shadows it, with a warning); all scoped to the repo so results are reproducible.
- **Outside a repo** it honors only `.formatignore`.
- With no `.gitignore` in scope (in or out of a repo), discovery falls back to skipping hidden directories and `dist`/`build`/`target`. `node_modules` and VCS directories are always skipped by a walk.
- A file or directory you name is still bounded by the ignore files, but not by the built-in skips; a named file's extension must be one tsv formats.

`format --list` prints the in-scope files without formatting them. `--content <source>` / `--stdin` (with `--parser svelte|typescript|js|css`) format or parse a string to stdout, read as the parser names; `format <path>` goes by the extension (`.js`, `.mjs` and `.cjs` are JS), and so does `parse <file>` unless `--parser` names something else. For TypeScript and JS, `--source-type script|module` sets the parse goal ([Formatting](#formatting)). `parse --locations` adds per-node `loc`. Exit codes — `format`: 0 clean, 1 would-change (`--check`), 2 errors; `parse`: 0 parsed, 1 the input does not parse, 2 a usage or read error.

`strip` takes one TypeScript input — a `.ts`/`.mts`/`.cts` path, `--content`, or `--stdin` — and prints it as JS with every type blanked to whitespace ([Stripping types](#stripping-types)); `--check` prints nothing and only sets the exit code, for CI. Exit codes — `strip`: 0 stripped, 1 refused (TypeScript that type blanking cannot erase, such as an `enum`), 2 a parse error, an unreadable file or a usage error.

Files format in parallel; `--jobs N` overrides the worker count. If the platform package's CLI binary is missing or unrunnable, the bin falls back to a JS mirror of the same CLI over the addon. Both packages claim the `tsv` bin name, so install one or the other in a project.

## Usage

The package is ESM, and there is no initialization step (a CommonJS host loads it with `await import('@fuzdev/tsv')`). It has two entries: the root (`@fuzdev/tsv`) formats, strips types, lists imports and matches ignore files; the parser is `@fuzdev/tsv/parse`, so a process that never parses never loads it.

```javascript
import {format_svelte} from '@fuzdev/tsv';
import {parse_typescript} from '@fuzdev/tsv/parse';

const formatted = format_svelte('<script>\nconst   x=1\n</script>'); // {ok: true, code}
const parsed = parse_typescript('const x = 1;'); // {ok: true, ast}: acorn-typescript-shaped, span-only
if (!parsed.ok) throw new Error(parsed.error.message);
```

### Formatting

`format_svelte` / `format_typescript` / `format_css` take a source `string` and return `{ok: true, code}` with the formatted `string`, or `{ok: false, error}` for a source they cannot format ([Errors](#errors)). Formatting itself is non-configurable; the options are about how TypeScript is read. `sourceType: 'script' | 'module'` is `format_typescript`'s parse goal:

- `'module'` — the source is a module, always strict.
- `'script'` — `await` is an ordinary identifier, `import`/`export` declarations, `import.meta` and a top-level `for await` are syntax errors, and the code is sloppy unless its own `"use strict"` prologue makes it strict (so `with` and legacy octal literals/escapes parse).
- omitted — not the same as `'module'`: the source is formatted as a module and, only if that parse fails, retried as a script. So a legacy sloppy script formats with no options at all, while anything the module grammar accepts is never reinterpreted.

A set value is exact. `parse_typescript` has no such fallback; there an omitted `sourceType` means `'module'`.

`dialect: 'js' | 'ts'` (default `'ts'`) says whether `format_typescript` reads the source as JS or TypeScript, where the two give one text different meanings: `f(a<b, c>(d))` is two comparisons in JS and one generic call in TypeScript. Pass `'js'` for a `.js`, `.mjs` or `.cjs` file, as the `tsv` command reads one. Type annotations are accepted at either value.

### Parsing

`parse_svelte` / `parse_typescript` / `parse_css`, from `@fuzdev/tsv/parse`, return `{ok: true, ast}` with the language's public AST — `start`/`end` offsets on every node and no per-node `loc` by default. A source that doesn't parse returns `{ok: false, error}` ([Errors](#errors)). The parsers take an optional `{locations?, sourceType?, dialect?}` bag, and `sourceType` and `dialect` are TypeScript-only. AST types are bundled and re-exported from the parse entry (`import type {...} from '@fuzdev/tsv/parse'`), with the parse option and result types. Keys, values and key presence match the canonical parser's (acorn-typescript, Svelte's, `parseCss`), a regex literal's `value` a `RegExp` and a BigInt literal's a `bigint` as in acorn; the order of the keys is tsv's own.

`locations: true` adds `loc` (and Svelte's `name_loc`). `reconstruct_locations` adds the same `loc` to a tree you already hold, and `create_locator(source, {language})` builds the line table once for sparse lookups (`position_at(offset)`, `loc_of(node)`). Both are exported from the parse entry and as the `@fuzdev/tsv/locations` entry point, pure JS that loads no native addon.

### Stripping types

`strip_typescript(source)` turns TypeScript into JS by blanking every type to whitespace — no transform, no sourcemap: every surviving character keeps its line and UTF-16 column. Where blanking alone would let the next line continue the statement, one `;`, `(` or `)` takes a blanked character's place.

It returns a result rather than throwing for what it finds in the source: `{ok: true, code}`, or `{ok: false, error}` with `error.kind` `'parse'`, `'too_deep'` (a source past tsv's depth limits, [below](#errors)) or `'refused'` (TypeScript that type blanking cannot erase, named by `error.construct`, with `start`/`end` spanning it). Most refusals are what TypeScript's `erasableSyntaxOnly` rejects — an `enum`, a value `namespace`, a parameter property, `import =`, `export =` and `<T>x` — so a codebase that type-checks under it meets only two rare spellings, which a pair of parentheses or braces keeps (`a + (b as T) / c`, `if (a) { abstract class C {} }`).

```javascript
import {strip_typescript} from '@fuzdev/tsv';

const result = strip_typescript('let id: string = "a";\nenum Color { Red }\n');
if (!result.ok && result.error.kind === 'refused') {
	result.error.construct; // 'enum'
	result.error.loc.start; // {line: 2, column: 0}
}
```

The one option is `sourceType`, read as `format_typescript` reads it.

### Listing imports

`parse_imports_typescript(source)` and `parse_imports_svelte(source)` list a source's module requests — every static `import`, re-export, dynamic `import(…)` and `import x = require(…)`, in source order — without handing you an AST: `{ok: true, hasModuleSyntax, records}`, or `{ok: false, error}` for a source that does not parse (`kind: 'parse'`) or is past the depth limits (`kind: 'too_deep'`). Each record is `{kind, start, end, specifier, typeOnly, phase, attributes}` — `kind` `'static'` / `'re_export'` / `'dynamic'` / `'import_equals'`, `specifier` `{value, start, end}` (the decoded string, its span quotes excluded) or `null` for a computed `import(x)`, `typeOnly` `'statement'` / `'specifiers'` / `null`, `phase` `'source'` / `'defer'` / `null`, `attributes` a `{start, end}` span or `null` — in UTF-16 offsets, the same records `@fuzdev/tsv-wasm` returns.

```javascript
import {parse_imports_svelte} from '@fuzdev/tsv';

const result = parse_imports_svelte('<script>\n\timport Button from "./Button.svelte";\n</script>\n');
if (result.ok) {
	result.records[0]?.specifier?.value; // './Button.svelte'
	result.hasModuleSyntax; // true
}
```

`parse_imports_typescript` takes `sourceType`, read as `strip_typescript` reads it, and `dialect`, read as `format_typescript` reads it; `parse_imports_svelte` takes neither.

### Options

Options behave as in `@fuzdev/tsv-wasm`: a supported key set to `undefined` reads as its default, and a `locations` key throws anywhere but a parser. Argument errors are thrown `TypeError`s:

- an unknown key, whatever its value;
- a wrong-typed or invalid value, or a source that is not a string or not well-formed UTF-16 (it holds a lone surrogate);
- a non-object second argument, arrays included — write `sources.map((s) => format_typescript(s))`, not `sources.map(format_typescript)`, which passes the index.

### File scoping

`IgnoreStack` is tsv's own hierarchical, git-faithful matcher plus its discovery policy, exported so tooling can reproduce exactly which files `tsv format` would touch — the same class `@fuzdev/tsv-wasm` exports; [`@fuzdev/tsv-format-wasm`](https://www.npmjs.com/package/@fuzdev/tsv-format-wasm) documents it with examples.

### Errors

A source that doesn't parse returns `{ok: false, error}` — from a parser, a formatter and the strip alike, the same result `@fuzdev/tsv-wasm` returns — with `error` a plain object (no stack; `postMessage`-able): `{kind: 'parse', message, frame, start, end, loc}`, typed `TsvParseError` (exported), in the same coordinates as the AST's own positions:

- `message` says what went wrong, on one line; `frame` is the excerpt under it — a `line:column` header and the source line, then a caret line — so `` `${message}\n${frame}` `` is the text the CLI prints.
- `start` and `end` are the error's UTF-16 offsets — a parse error is a point, so `end === start` — and `loc` is their `{start: {line, column}, end: {line, column}}` (1-based line, 0-based UTF-16 column).
- TypeScript counts ECMAScript line terminators (LF, CR, CRLF, U+2028, U+2029) and a leading BOM; Svelte (`<script>`, `<style>` and template expressions included) and CSS count LF alone and leave a leading BOM out.
- A formatter reports positions in your source as written, CRLF line endings included.

```javascript
import {format_typescript} from '@fuzdev/tsv';

const result = format_typescript('let a;\nconst = ;');
if (!result.ok) {
	result.error.kind; // 'parse'
	result.error.message; // "Expected identifier or destructuring pattern, found '='"
	result.error.frame; // '2:7 const = ;\n          ^ here'
	[result.error.start, result.error.loc.start]; // [13, {line: 2, column: 6}]
}
```

`format_svelte` can also refuse a source that parses: a lone CR inside a `//` comment between a tag's attributes, which its line-ending fold would end early. The refusal is `{kind: 'refused', …}` (typed `FormatRefusedError`), its span the CR.

What still throws is what no result can report: an argument error (a `TypeError`, above), a source over the 4 GiB size cap, and the engine failures below.

A Rust panic — always a tsv bug, please report it — is thrown as an `Error` whose message starts `panic: `, rather than aborting the process. Stack overflow is the one crash that could still abort (a bare `SIGSEGV`), and tsv's depth limits keep it out of reach: a source nested past them returns `{ok: false, error}` with `error.kind` `'too_deep'` (typed `TooDeepError`), and every input under them fits a 2 MiB thread ([docs/cli.md](https://github.com/fuzdev/tsv/blob/main/docs/cli.md#recursion-depth)). A main thread and a default `worker_threads` worker both hold that; only a worker started with `resourceLimits.stackSizeMb` below 2 is at risk.

## Status

The formatters are near production-ready. A long tail of rare bugs remains and APIs may still change; reports are appreciated.

## License

`0BSD AND BSD-3-Clause`: tsv's own code is [0BSD](LICENSE), and the WHATWG named character reference table compiled in is BSD-3-Clause — see [NOTICE](https://github.com/fuzdev/tsv/blob/main/crates/tsv_html/NOTICE), which ships in this package.
