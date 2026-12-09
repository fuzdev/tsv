# @fuzdev/tsv-parse-wasm

> parser for Svelte, TypeScript, and CSS

Rust-based parser compiled to WASM, whose AST is compatible with **Svelte's parser** + **acorn** + **acorn-typescript**.

Parsing only — for formatting, see [`@fuzdev/tsv-format-wasm`](https://www.npmjs.com/package/@fuzdev/tsv-format-wasm), or [`@fuzdev/tsv-wasm`](https://www.npmjs.com/package/@fuzdev/tsv-wasm) for both plus the type strip (`strip_typescript`), the import records (`parse_imports_typescript` / `parse_imports_svelte`) and a CLI. On Node.js and Bun, [`@fuzdev/tsv`](https://www.npmjs.com/package/@fuzdev/tsv) is the native build of the same API.

Docs and benchmarks: [tsv.fuz.dev](https://tsv.fuz.dev/). Source and conformance notes: [github.com/fuzdev/tsv](https://github.com/fuzdev/tsv).

## Install

```bash
npm i @fuzdev/tsv-parse-wasm
```

Requires Node.js 22+; Bun works too, and browsers via `init()` (below).

TypeScript declarations are bundled. They name the DOM lib's `fetch` and `WebAssembly` types (for `init()` and the compiled module), so a project type-checking them needs `"dom"` in its `lib`, or `skipLibCheck`.

## Usage

In Node.js and Bun, WASM is initialized synchronously at import time — zero config. In browsers and bundlers, call `await init()` once first (Vite, Webpack, and Rollup resolve the WASM asset automatically; `init_sync({ module })` is also exported for Workers and custom loading).

```typescript
import {parse_css, parse_svelte, parse_typescript} from '@fuzdev/tsv-parse-wasm';
import type {Program, Root, StyleSheetFile} from '@fuzdev/tsv-parse-wasm';

const parsed = parse_svelte('<script>const x = 1;</script>');
if (!parsed.ok) throw new Error(parsed.error.message);
const root: Root = parsed.ast;

const program = parse_typescript('const x: number = 1;'); // {ok: true, ast: Program} or {ok: false, error}
const stylesheet = parse_css('a { color: red }');
if (program.ok && stylesheet.ok) {
	const nodes: [Program, StyleSheetFile] = [program.ast, stylesheet.ast];
}
```

Three parsers, each returning the AST its canonical parser returns: `parse_svelte` Svelte's modern `parse` AST, `parse_typescript` ESTree as acorn + acorn-typescript emit it, and `parse_css` Svelte's `parseCss` AST. Each takes a source `string` and an optional options object, and returns a result: `{ok: true, ast}`, or `{ok: false, error}` for a source that doesn't parse ([below](#errors-and-depth-limits)). The AST is **span-only** by default: `start`/`end` offsets on every node, no per-node `loc` (line/column) and no Svelte `name_loc` — pass `{locations: true}` for those.

AST types are bundled in `tsv_ast.d.ts` and re-exported from the package — `import type` any node directly. The parsers read a compact binary form of the wire straight out of WASM memory and decode it to objects in JS — the same tree `JSON.parse` makes of the wire, key order included, but that a regex literal's `value` is a `RegExp` (`null` where the runtime refuses it) and a BigInt literal's a `bigint`, as acorn's are, where the JSON wire can hold only `{}` and the digits. Its keys, values and key presence match the canonical parser's (acorn-typescript, Svelte's, `parseCss`); the order of the keys is tsv's own, one per node type.

The parse family is also the `@fuzdev/tsv-parse-wasm/parse` entry — the same functions and types under the subpath `@fuzdev/tsv-wasm` and `@fuzdev/tsv` publish their parsers at, so switching packages changes only the package name (the WASM entries also re-export `init` / `init_sync` / `reinstantiate` there, which the native `@fuzdev/tsv` has no use for):

```typescript
import {parse_svelte} from '@fuzdev/tsv-parse-wasm/parse';
import type {Root} from '@fuzdev/tsv-parse-wasm/parse';

const parsed = parse_svelte('<p>x</p>');
if (parsed.ok) {
	const root: Root = parsed.ast;
}
```

To parse across threads, compile once and share: the main entry exports `wasm_module`, the compiled `WebAssembly.Module`, and the `@fuzdev/tsv-parse-wasm/worker` subpath is the same API without import-time initialization, so a worker calls `init_sync({module: wasm_module})` on the module handed to it (`workerData` or `postMessage`) instead of compiling again. `wasm_module` is exported by the Node/Bun entry alone; in a browser Worker call `await init()`, or `postMessage` a `WebAssembly.Module` you compiled yourself.

For the span-only AST as a JSON string — to write it to disk or the wire — stringify it with a replacer for those two values, as acorn's tree needs one (`JSON.stringify` throws on a `bigint`): spelling a BigInt literal's value as its digits and a regex literal's as `{}` gives that wire, byte for byte what the native `tsv parse` prints.

### Options

Every parser takes an optional acorn-style options object:

- `locations` (default `false`) — add per-node `loc` (line/column), as acorn's `locations: true` does, and Svelte's `name_loc`. Built in JS as the tree is decoded, in the key order `tsv parse --locations` writes — `loc` right after `end`, `name_loc` right after `name` — so the tree, stringified as above, is that command's output ([below](#reconstructing-linecolumn)).
- `sourceType` (TypeScript only; omitted means `'module'`) — the parse goal. At `'script'`, `await` is an ordinary identifier, `import`/`export`/`import.meta` and a top-level `for await` are syntax errors, and the code is sloppy unless a `"use strict"` prologue makes it strict; a module is always strict. `parse_svelte` and `parse_css` throw on a set `sourceType`.

A supported key set to `undefined` reads as its default — `sourceType: undefined` included on Svelte and CSS — so one options bag forwards to every object parser. Argument errors are thrown `TypeError`s:

- an unknown key, whatever its value;
- a wrong-typed or invalid value, or a source that is not a string or not well-formed UTF-16 (it holds a lone surrogate);
- a non-object second argument, arrays included — write `sources.map((s) => parse_typescript(s))`, not `sources.map(parse_typescript)`, which passes the index.

### Reconstructing line/column

For a tree you already hold, `reconstruct_locations` — a pure-JS helper the package also exports — adds the same `loc` that `{locations: true}` builds:

```typescript
import {parse_typescript, reconstruct_locations} from '@fuzdev/tsv-parse-wasm';

const src = 'const x = 1;\n';
const located = parse_typescript(src, {locations: true});
// on success every node carries loc: {start: {line, column}, end: {line, column}}
// the same data, in two steps (the helper appends its keys last):
const parsed = parse_typescript(src);
if (parsed.ok) {
	const same = reconstruct_locations(parsed.ast, src);
}
```

`reconstruct_locations(ast, source)` adds `loc` to every object with `start`/`end` and `name_loc` to Svelte elements, attributes, and directives, **in place** (keys appended last), and returns the tree; `structuredClone` it first to keep the input. The tree must be acyclic — the parse's own, or a clone of it; one given `parent` back-pointers never finishes.

- Lines follow the document's rule: ECMAScript's terminators for TypeScript (as acorn counts them), LF alone for a whole Svelte document and for CSS. Offsets are UTF-16 units; a leading BOM counts in TypeScript offsets, not in Svelte or CSS ones.
- On the nodes where Svelte's own `loc` carries a `character` offset (listed on the bundled `Position` type), so does this one.
- For Svelte it is a superset of Svelte's own output (which has `loc` only on acorn-parsed nodes), following the offsets where Svelte's `loc` departs from them ([docs/conformance_svelte.md](https://github.com/fuzdev/tsv/blob/main/docs/conformance_svelte.md)).
- The language is read off the root (`Root`, `StyleSheetFile`, or a whole-source `Program`); pass `{language}` for a subtree, or it throws rather than guess.

For sparse lookups, `create_locator(source, {language})` builds the line table once for `position_at(offset)`, `loc_of(node)` (`null` for a node without numeric `start`/`end`) and `reconstruct(ast)`. Its `language` (`'typescript'`, `'svelte'`, or `'css'`) is required.

```typescript
import {create_locator, parse_typescript} from '@fuzdev/tsv-parse-wasm';

const src = 'let a;\nlet b;';
const locator = create_locator(src, {language: 'typescript'});
const parsed = parse_typescript(src);
if (parsed.ok) {
	const [, b] = parsed.ast.body;
	locator.loc_of(b); // {start: {line: 2, column: 0}, end: {line: 2, column: 6}}
}
locator.position_at(7); // {line: 2, column: 0}
```

A locator's single lookups throw a `RangeError` for an offset or span the text doesn't hold (a `TypeError` for an offset that isn't a number, or a node whose `start`/`end` getter throws); the whole-tree forms check nothing per node. A missing or unknown `language`, an uninferable root, or a non-string source throws a `TypeError`. So does an options argument that isn't an object, or a key other than `language` — a typo like `{langauge: 'css'}` throws rather than falling back to inference.

`reconstruct_locations` and `create_locator` are also the `@fuzdev/tsv-parse-wasm/locations` entry point, pure JS that loads no WASM; the `SourceLocation` and `Position` types they return come from the package root.

### Errors and depth limits

A source that doesn't parse returns `{ok: false, error}` with `error` a plain object (no stack; `postMessage`-able) — `{kind: 'parse', message, frame, start, end, loc}`, typed `TsvParseError` (exported) — in the AST's coordinates ([above](#reconstructing-linecolumn)):

- `message` says what went wrong, on one line; `frame` is the excerpt under it — a `line:column` header and the source line, then a caret line — so `` `${message}\n${frame}` `` is the text the CLI prints.
- `start` and `end` are the error's UTF-16 offsets — a parse error is a point, so `end === start` — and `loc` is their `{start: {line, column}, end: {line, column}}` (1-based line, 0-based UTF-16 column), shaped like a node's: `create_locator(source, {language}).loc_of(result.error)` equals it.
- The frame's header is `loc.start` as `line:column + 1`.

```javascript
import {parse_typescript} from '@fuzdev/tsv-parse-wasm';

const result = parse_typescript('let a;\nconst = ;');
if (!result.ok) {
	result.error.kind; // 'parse'
	result.error.message; // "Expected identifier or destructuring pattern, found '='"
	result.error.frame; // '2:7 const = ;\n          ^ here'
	[result.error.start, result.error.loc.start]; // [13, {line: 2, column: 6}]
}
```

What still throws is what no result can report: an argument error (a `TypeError`, above), a source over the 4 GiB size cap, and the engine failures below.

A Rust panic — always a tsv bug, please report it — surfaces as a `RuntimeError: unreachable` with the real message on `console.error`; the instance survives it, so the next call works.

Deeply nested input has a ceiling, and tsv draws it before the engine's stacks do: a source nested or chained past tsv's depth limits is refused with a result of its own kind, `{ok: false, error}` with `error.kind` `'too_deep'` (typed `TooDeepError`, exported; a parse error's shape and point, but no verdict on the grammar), and every input under them fits the WASM engine on a JavaScript main thread — graded with every shape the limits count at its deepest accepted depth, on a Node main thread both before and after the engine optimizes, under V8's default tiering (the limits, the stack contract and each host's ceiling are in the repo's [docs/cli.md](https://github.com/fuzdev/tsv/blob/main/docs/cli.md#recursion-depth)). Run on a smaller stack than that, or on an engine flagged to compile everything optimized up front, a deep call can still overflow: it traps (`memory access out of bounds`, or a `RangeError` from the engine's own stack), and unlike a parse error or a panic it **poisons the instance** — every later call throws the same thing. `reinstantiate()` is the recovery: it synchronously swaps in a fresh instance from the already-compiled module (no recompile — same environment constraints as `init_sync`), and every import keeps working against it.

## Status

A long tail of rare bugs remains and APIs may still change; reports are appreciated.

## License

`0BSD AND BSD-3-Clause`: tsv's own code is [0BSD](LICENSE), and the WHATWG named character reference table compiled in is BSD-3-Clause — see [NOTICE](https://github.com/fuzdev/tsv/blob/main/crates/tsv_html/NOTICE), which ships in this package.
