# @fuzdev/tsv-format-wasm

> formatter for Svelte, TypeScript, and CSS

Rust-based formatter compiled to WASM. A near-Prettier formatter that tracks **Prettier** + **prettier-plugin-svelte** closely, with documented divergences.

tsv is non-configurable: settings are fixed at Prettier's defaults except `printWidth: 100`, `useTabs: true`, `singleQuote: true`, and `trailingComma: 'none'` — no options, like `gofmt` and Black.

Formatting only — for parser / AST extraction, see [`@fuzdev/tsv-parse-wasm`](https://www.npmjs.com/package/@fuzdev/tsv-parse-wasm), or [`@fuzdev/tsv-wasm`](https://www.npmjs.com/package/@fuzdev/tsv-wasm) for both plus the type strip (`strip_typescript`), the import records (`parse_imports_typescript` / `parse_imports_svelte`) and a CLI. On Node.js and Bun, [`@fuzdev/tsv`](https://www.npmjs.com/package/@fuzdev/tsv) is the native build of the same API.

Docs and benchmarks: [tsv.fuz.dev](https://tsv.fuz.dev/). Source and conformance notes: [github.com/fuzdev/tsv](https://github.com/fuzdev/tsv).

## Install

```bash
npm i @fuzdev/tsv-format-wasm
```

Requires Node.js 22+; Bun works too, and browsers via `init()` (below).

TypeScript declarations are bundled. They name the DOM lib's `fetch` and `WebAssembly` types (for `init()` and the compiled module), so a project type-checking them needs `"dom"` in its `lib`, or `skipLibCheck`.

## Usage

Three formatting functions: `format_svelte`, `format_typescript`, `format_css`. Each takes a source `string` and returns a result: `{ok: true, code}` with the formatted `string`, or `{ok: false, error}` for a source it cannot format (below).

### Node.js, Bun

Zero config — WASM is initialized synchronously at import time:

```javascript
import {format_css, format_svelte, format_typescript} from '@fuzdev/tsv-format-wasm';

const result = format_svelte('<script>\nconst   x=1\n</script>');
if (result.ok) console.log(result.code);
```

### Browsers and bundlers

Call `await init()` once before formatting. Bundlers that understand `new URL('./file.wasm', import.meta.url)` (Vite, Webpack, Rollup) resolve the WASM asset automatically:

```javascript
import {format_svelte, init} from '@fuzdev/tsv-format-wasm';

await init();
const result = format_svelte('<script>\nconst   x=1\n</script>');
```

`init_sync({ module })` is also exported for Workers and custom loading.

### Options

Each function also takes an optional trailing options object. Formatting itself is non-configurable, so the options are about how TypeScript is read. `sourceType: 'script' | 'module'` is `format_typescript`'s parse goal:

- `'module'` — the source is a module, always strict.
- `'script'` — `await` is an ordinary identifier, `import`/`export` declarations, `import.meta` and a top-level `for await` are syntax errors, and the code is sloppy unless its own `"use strict"` prologue makes it strict (so `with` and legacy octal literals/escapes parse).
- omitted — not the same as `'module'`: the source is formatted as a module and, only if that parse fails, retried as a script. So a legacy sloppy script formats with no options at all, while anything the module grammar accepts is never reinterpreted.

A set value is exact.

`dialect: 'js' | 'ts'` (default `'ts'`) says whether `format_typescript` reads the source as JS or TypeScript, where the two give one text different meanings: `f(a<b, c>(d))` is two comparisons in JS and one generic call in TypeScript. Pass `'js'` for a `.js`, `.mjs` or `.cjs` file. Type annotations are accepted at either value.

`format_svelte`/`format_css` throw on a set `sourceType` or `dialect`. A supported key set to `undefined` reads as its default, so one options object forwards to every formatter. Argument errors are thrown `TypeError`s:

- an unknown key, whatever its value;
- a wrong-typed or invalid value, or a source that is not a string or not well-formed UTF-16 (it holds a lone surrogate);
- a non-object second argument, arrays included — write `sources.map((s) => format_typescript(s))`, not `sources.map(format_typescript)`, which passes the index.

### Errors and depth limits

A source that doesn't parse returns `{ok: false, error}` with `error` a plain object (no stack; `postMessage`-able) — `{kind: 'parse', message, frame, start, end, loc}`, typed `TsvParseError` (exported):

- `message` says what went wrong, on one line; `frame` is the excerpt under it — a `line:column` header and the source line, then a caret line — so `` `${message}\n${frame}` `` is the text the CLI prints.
- `start` and `end` are the error's UTF-16 offsets — a parse error is a point, so `end === start` — and `loc` is their `{start: {line, column}, end: {line, column}}` (1-based line, 0-based UTF-16 column).
- TypeScript counts ECMAScript line terminators (LF, CR, CRLF, U+2028, U+2029) and a leading BOM; Svelte (`<script>`, `<style>` and template expressions included) and CSS count LF alone and leave a leading BOM out.
- The position is into your source as written, CRLF line endings included.

```javascript
import {format_typescript} from '@fuzdev/tsv-format-wasm';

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

A Rust panic — always a tsv bug, please report it — surfaces as a `RuntimeError: unreachable` with the real message on `console.error`; the instance survives it, so the next call works.

Deeply nested input has a ceiling: a source nested past tsv's depth limits returns `{ok: false, error}` with `error.kind` `'too_deep'` (typed `TooDeepError`), and every input under them fits the WASM engine on a JS main thread ([docs/cli.md](https://github.com/fuzdev/tsv/blob/main/docs/cli.md#recursion-depth)). On a smaller stack a deep call can still overflow: it traps and **poisons the instance**, so every later call throws the same thing. `reinstantiate()` recovers, synchronously swapping in a fresh instance from the already-compiled module. Objects created before the swap (an `IgnoreStack`) are invalidated: every method on a stale one throws, and `free()` on it is a safe no-op.

### Worker pools

To format across threads, compile once and share: the main entry exports `wasm_module`, the compiled `WebAssembly.Module`, and the `@fuzdev/tsv-format-wasm/worker` subpath is the same API without the import-time initialization, so a worker starts from that module instead of compiling the WASM again. `wasm_module` is the Node/Bun entry's alone, so in a browser Worker call `await init()` instead.

<!-- typecheck: node -->
```typescript
// main thread
import {Worker} from 'node:worker_threads';
import {wasm_module} from '@fuzdev/tsv-format-wasm';
new Worker(new URL('./worker.js', import.meta.url), {workerData: {wasm_module}});

// worker.js
import {workerData} from 'node:worker_threads';
import {format_typescript, init_sync} from '@fuzdev/tsv-format-wasm/worker';
init_sync({module: workerData.wasm_module});
```

### File scoping (`IgnoreStack`)

For tooling that needs tsv's exact file scoping, this package also exports an `IgnoreStack` class — the same hierarchical, git-faithful matcher the `tsv` CLI uses (per-directory `.gitignore` layers plus one override layer per directory, fed by `.formatignore` or, failing that, `.prettierignore`) to decide which files it formats. Build it from a repo's ignore files (one layer per directory, anchored at that directory), then query per path. Walking directories is the caller's job, but the class also carries tsv's discovery policy — `classify_dir`, `should_format_file`, `is_path_pruned`, `path_shadow_warning`, `excluded_argument_warning`, `unsupported_extension_error`, `unresolvable_root_error`, `shadow_warning`, `prettierignore_outside_repo_warning`, `prettierignore_shadowed_warning`, and `gitignore_symlink_warning` — so a walker reproduces the CLI's decisions, and its warnings, exactly.

```javascript
import {IgnoreStack} from '@fuzdev/tsv-format-wasm';

const stack = new IgnoreStack();
stack.push_gitignore('', 'build/\n*.log\n'); // a .gitignore (anchor '' = root)
stack.push_formatignore('', '!keep.log\n'); // a .formatignore, evaluated after the gitignores
stack.is_ignored('build/out.js', false); // → true
stack.is_ignored('keep.log', false); // → false (the override layer re-includes it)
```

The class checks its arguments in the WASM binding rather than the shared facade, so pass the declared types.

## Status

The formatters are near production-ready. A long tail of rare bugs remains and APIs may still change; reports are appreciated.

## License

`0BSD AND BSD-3-Clause`: tsv's own code is [0BSD](LICENSE), and the WHATWG named character reference table compiled in is BSD-3-Clause — see [NOTICE](https://github.com/fuzdev/tsv/blob/main/crates/tsv_html/NOTICE), which ships in this package.
