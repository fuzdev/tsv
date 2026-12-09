# @fuzdev/tsv-wasm

> precise language tools for TypeScript/JS, CSS, and Svelte in Rust

Rust-based formatter + parser + type stripper + import lister compiled to WASM — the full tool in one package, with a `tsv` CLI. A near-Prettier formatter that tracks **Prettier** + **prettier-plugin-svelte** closely (with documented divergences), plus a parser whose AST is compatible with **Svelte's parser** + **acorn** + **acorn-typescript**.

tsv is non-configurable: formatter settings are fixed at Prettier's defaults except `printWidth: 100`, `useTabs: true`, `singleQuote: true`, and `trailingComma: 'none'` — no options, like `gofmt` and Black.

Only need one half? The subset packages ship smaller WASM blobs: [`@fuzdev/tsv-format-wasm`](https://www.npmjs.com/package/@fuzdev/tsv-format-wasm) (format only) and [`@fuzdev/tsv-parse-wasm`](https://www.npmjs.com/package/@fuzdev/tsv-parse-wasm) (parse only); neither carries the type strip or the import records. On Node.js and Bun, [`@fuzdev/tsv`](https://www.npmjs.com/package/@fuzdev/tsv) is the native build of the same API and CLI.

Docs and benchmarks: [tsv.fuz.dev](https://tsv.fuz.dev/). Source and conformance notes: [github.com/fuzdev/tsv](https://github.com/fuzdev/tsv).

## Install

```bash
npm i -D @fuzdev/tsv-wasm
```

Requires Node.js 22+; Bun works too, and browsers via `init()` (below).

TypeScript declarations are bundled. They name the DOM lib's `fetch` and `WebAssembly` types (for `init()` and the compiled module), so a project type-checking them needs `"dom"` in its `lib`, or `skipLibCheck`.

## CLI

```bash
npx @fuzdev/tsv-wasm format src        # format .ts/.mts/.cts/.js/.mjs/.cjs/.svelte/.css in place, recursively
npx @fuzdev/tsv-wasm format --check .  # CI: exit 1 if anything would change
npx @fuzdev/tsv-wasm format --list .   # list the in-scope files, format nothing
npx @fuzdev/tsv-wasm parse file.svelte # JSON AST to stdout (--pretty to indent)
npx @fuzdev/tsv-wasm strip file.ts     # TypeScript to JS on stdout, every position kept
```

Installed, the bin is `tsv`.

Directories recurse over the JS/TS family (`.ts`/`.mts`/`.cts`/`.js`/`.mjs`/`.cjs`), `.svelte`, and `.css` with gitignore-aware discovery:

- **Inside a git repo** it honors `.gitignore`, then `.formatignore` — both hierarchical, like git — plus `.prettierignore` as a drop-in fallback, read in any directory that has no `.formatignore` of its own (a sibling `.formatignore` shadows it, with a warning); all scoped to the repo so results are reproducible.
- **Outside a repo** it honors only `.formatignore`.
- With no `.gitignore` in scope (in or out of a repo), discovery falls back to skipping hidden directories and `dist`/`build`/`target`. `node_modules` and VCS directories are always skipped by a walk.
- A path you name — file or directory — is bounded by the ignore files alone: one they exclude is skipped (with a warning, unless it is a file your `.formatignore` or `.prettierignore` excludes), while the built-in skips never apply to it; a named file's extension must still be one tsv formats.

`format --list` prints the discovered in-scope files without formatting — a read-only view of what `format` would touch. `--content <source>` / `--stdin` (with `--parser svelte|typescript|css`, `ts` an alias of `typescript`) format or parse strings to stdout. A command takes one input — a path, `--content` or `--stdin`; naming two is a usage error. For TypeScript, `--source-type script|module` (`parse` defaults to `module`; `format` takes an unset flag as *none named* — module, retried as a script, except a `.mjs`/`.mts` path, a module by its own name, which takes no retry — and accepts it on `--content`/`--stdin` only) selects the parse goal — at `script`, `await` is an ordinary identifier, `import`/`export`/`import.meta` and a top-level `for await` are errors, and the code is sloppy unless its own `"use strict"` prologue makes it strict (so `with` and legacy octal literals/escapes parse). `parse` emits the span-only wire (no per-node `loc`; Svelte also no `name_loc`); `parse --locations` adds them. Exit codes — `format`: 0 clean, 1 would-change (`--check`), 2 errors; `parse`: 0 parsed, 1 the input does not parse, 2 a usage or read error.

`strip` takes one TypeScript input — a `.ts`/`.mts`/`.cts` path (a `.svelte.ts` rune module included; a JavaScript path is refused rather than read as TypeScript), `--content`, or `--stdin` — and prints it as JS with every type blanked to whitespace, so every surviving character keeps its line and column ([Stripping types](#stripping-types)). `--check` writes nothing to stdout and only sets the exit code, for CI (a refusal or parse error still says why on stderr). The parse goal is `format`'s: a module, retried as a script if that fails (a `.mts` path takes no retry), or the one `--source-type script|module` names for `--content`/`--stdin`. Exit codes — `strip`: 0 stripped, 1 refused (TypeScript that type blanking cannot erase, such as an `enum`), 2 a parse error, an unreadable file or a usage error.

Large trees format across worker threads — `--jobs N` sets the count, and the default is sized to your machine. Small ones stay on a single thread, where spinning a pool up would cost more than it saves. This CLI runs the WASM build; on Node.js and Bun, [`@fuzdev/tsv`](https://www.npmjs.com/package/@fuzdev/tsv) ships tsv's real native CLI binary and its `tsv` bin execs it — the faster option there. Both packages claim the `tsv` bin name, so install one or the other in a project.

## Library usage

In Node.js and Bun, WASM is initialized synchronously at import time — zero config. In browsers and bundlers, call `await init()` once first (Vite, Webpack, and Rollup resolve the WASM asset automatically; `init_sync({ module })` is also exported for Workers and custom loading).

The package has two entries over one WASM instance: the root (`@fuzdev/tsv-wasm`) formats, strips types, lists imports and matches ignore files, and exports the WASM lifecycle; the parser is `@fuzdev/tsv-wasm/parse`, so code that never parses never loads it. `./parse` re-exports the root's `init`, `init_sync` and `reinstantiate`, so code that only parses imports everything from that one path; one `init()` from either entry serves both.

```typescript
import {format_svelte} from '@fuzdev/tsv-wasm';
import {parse_svelte} from '@fuzdev/tsv-wasm/parse';
import type {Root} from '@fuzdev/tsv-wasm/parse';

const formatted = format_svelte('<script>\nconst   x=1\n</script>');
if (formatted.ok) console.log(formatted.code);
const parsed = parse_svelte('<script>const x = 1;</script>');
if (!parsed.ok) throw new Error(parsed.error.message);
const root: Root = parsed.ast;
```

### Formatting and parsing

Three formatters (`format_svelte`, `format_typescript`, `format_css`) take a source `string` and return `{ok: true, code}` with the formatted `string`. Three parsers, from `@fuzdev/tsv-wasm/parse`, return `{ok: true, ast}` with the AST their canonical parser returns — `parse_svelte` Svelte's modern `parse` AST, `parse_typescript` ESTree as acorn + acorn-typescript emit it, `parse_css` Svelte's `parseCss` AST — span-only by default, `start`/`end` offsets on every node and no per-node `loc` (stringified, it is the span-only wire `tsv parse` prints, given a replacer for the two literal values below). For a source they cannot handle, all return `{ok: false, error}` ([below](#errors-and-depth-limits)), as the strip does. AST types are bundled in `tsv_ast.d.ts` and re-exported from the parse entry — `import type` any node from `@fuzdev/tsv-wasm/parse`. The parsers read a compact binary form of the wire straight out of WASM memory and decode it to objects in JS — the same tree `JSON.parse` makes of the wire, key order included, but that a regex literal's `value` is a `RegExp` (`null` where the runtime refuses it) and a BigInt literal's a `bigint`, as acorn's are, where the JSON wire can hold only `{}` and the digits (`JSON.stringify` throws on a `bigint`, so spell it as its digits and a regex as `{}` to print the wire). Its keys, values and key presence match the canonical parser's (acorn-typescript, Svelte's, `parseCss`); the order of the keys is tsv's own, one per node type.

### Options

Every export takes `(source, options?)` with an acorn-style options object.

`{sourceType: 'script' | 'module'}` sets TypeScript's parse goal — at `'script'` the code is sloppy unless its own `"use strict"` prologue makes it strict. `parse_svelte`/`parse_css` and `format_svelte`/`format_css` throw on a set value. An **omitted** `sourceType` is `'module'` to a parser, while a formatter or the strip parses as a module and retries as a script only if that fails, so a legacy sloppy script formats and strips with no options; a set value is exact on all three. When both grammars reject a format's or a strip's source, the error is the one that best explains the failure (the rule is in the repo's [docs/cli.md](https://github.com/fuzdev/tsv/blob/main/docs/cli.md#multi-file-formatting)).

The object parsers also take `{locations: true}`, adding per-node `loc` (line/column, as acorn's `locations: true` does) and Svelte's `name_loc`, built in JS as the tree is decoded, in the key order `tsv parse --locations` writes (`loc` right after `end`, `name_loc` right after `name`). Every other export throws on a `locations` key, whatever its value, so only a `sourceType`-only bag forwards to any export.

A supported key set to `undefined` reads as its default — `sourceType: undefined` included on Svelte and CSS. Argument errors are thrown `TypeError`s:

- an unknown key, whatever its value;
- a wrong-typed or invalid value, or a source that is not a string or not well-formed UTF-16 (it holds a lone surrogate);
- a non-object second argument, arrays included — write `sources.map((s) => format_typescript(s))`, not `sources.map(format_typescript)`, which passes the index.

### Reconstructing line/column

For a tree you already hold, `reconstruct_locations` — a pure-JS helper the parse entry also exports — adds the same `loc` that `{locations: true}` builds:

```typescript
import {parse_typescript, reconstruct_locations} from '@fuzdev/tsv-wasm/parse';

const src = 'const x = 1;\n';
const located = parse_typescript(src, {locations: true});
// the same data, in two steps (the helper appends its keys last):
const parsed = parse_typescript(src);
if (parsed.ok) {
	const same = reconstruct_locations(src, parsed.ast);
}
```

It adds `loc` to every object with `start`/`end` and `name_loc` to Svelte elements, attributes, and directives, **in place** (keys appended last); `structuredClone` the tree first to keep the input. The tree must be acyclic — the parse's own, or a clone of it; one given `parent` back-pointers never finishes.

- Lines follow the document's rule: ECMAScript's terminators for TypeScript (as acorn counts them), LF alone for a whole Svelte document and for CSS. Offsets are UTF-16 units; a leading BOM counts in TypeScript offsets, not in Svelte or CSS ones.
- On the nodes where Svelte's own `loc` carries a `character` offset (listed on the bundled `Position` type), so does this one.
- For Svelte it is a superset of Svelte's own output (which has `loc` only on acorn-parsed nodes), following the offsets where Svelte's `loc` departs from them ([docs/conformance_svelte.md](https://github.com/fuzdev/tsv/blob/main/docs/conformance_svelte.md)).
- The language is read off the root (`Root`, `StyleSheetFile`, or a whole-source `Program`); pass `{language}` for a subtree, or it throws rather than guess.

For sparse lookups, `create_locator(source, {language})` builds the line table once for `position_at(offset)`, `loc_of(node)` (`null` for a node without numeric `start`/`end`) and `reconstruct(ast)`. Its `language` (`'typescript'`, `'svelte'`, or `'css'`) is required.

```typescript
import {create_locator, parse_typescript} from '@fuzdev/tsv-wasm/parse';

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

`reconstruct_locations` and `create_locator` are also the `@fuzdev/tsv-wasm/locations` entry point, pure JS that loads no WASM; the `SourceLocation` and `Position` types they return come from `@fuzdev/tsv-wasm/parse`.

### Errors and depth limits

A source that doesn't parse returns `{ok: false, error}` — from a parser, a formatter and the strip alike — with `error` a plain object (no stack; `postMessage`-able): `{kind: 'parse', message, frame, start, end, loc}`, typed `TsvParseError` (exported), in the AST's coordinates ([above](#reconstructing-linecolumn)):

- `message` says what went wrong, on one line; `frame` is the excerpt under it — a `line:column` header and the source line, then a caret line — so `` `${message}\n${frame}` `` is the text the CLI prints.
- `start` and `end` are the error's UTF-16 offsets — a parse error is a point, so `end === start` — and `loc` is their `{start: {line, column}, end: {line, column}}` (1-based line, 0-based UTF-16 column), shaped like a node's: `create_locator(source, {language}).loc_of(result.error)` equals it.
- The frame's header is `loc.start` as `line:column + 1`.
- A formatter reports positions in your own source, CRLF line endings included — the error a parser reports (its `message` can differ where it quotes source text, which a formatter reads with line endings folded to LF), except that with no `sourceType`, `format_typescript` may report its script retry's error instead.

```javascript
import {format_typescript} from '@fuzdev/tsv-wasm';

const result = format_typescript('let a;\nconst = ;');
if (!result.ok) {
	result.error.kind; // 'parse'
	result.error.message; // "Expected identifier or destructuring pattern, found '='"
	result.error.frame; // '2:7 const = ;\n          ^ here'
	[result.error.start, result.error.loc.start]; // [13, {line: 2, column: 6}]
}
```

`format_svelte` refuses one source that does parse: a lone CR (not part of a CRLF) with comment text after it inside a `//` comment between a tag's attributes, which Svelte ends at LF alone — the formatter's CR-to-LF fold would end that comment early and turn the rest of its line into markup. The refusal is `{kind: 'refused', message, frame, start, end, loc}` (typed `FormatRefusedError`), its span the CR.

What still throws is what no result can report: an argument error (a `TypeError`, above), a source over the 4 GiB size cap, and the engine failures below.

A Rust panic — always a tsv bug, please report it — surfaces as a `RuntimeError: unreachable` with the real message on `console.error`; the instance survives it, so the next call works.

Deeply nested input has a ceiling, and tsv draws it before the engine's stacks do: a source nested or chained past tsv's depth limits is refused with a result of its own kind, `{ok: false, error}` with `error.kind` `'too_deep'` (typed `TooDeepError`, exported; a parse error's shape and point, but no verdict on the grammar) — counting the parens the formatter would add, so the output of any source it accepts parses again — and every input under them fits the WASM engine on a JavaScript main thread — graded with every shape the limits count at its deepest accepted depth, on a Node main thread both before and after the engine optimizes, under V8's default tiering (the limits, the stack contract and each host's ceiling are in the repo's [docs/cli.md](https://github.com/fuzdev/tsv/blob/main/docs/cli.md#recursion-depth)). Run on a smaller stack than that, or on an engine flagged to compile everything optimized up front, a deep call can still overflow: it traps (`memory access out of bounds`, or a `RangeError` from the engine's own stack), and unlike a parse error or a panic it **poisons the instance** — every later call throws the same thing. `reinstantiate()` is the recovery: it synchronously swaps in a fresh instance from the already-compiled module (no recompile — same environment constraints as `init_sync`), and every import keeps working against it. Objects created before the swap (an `IgnoreStack`) are invalidated — rebuild them after: every method on a stale one throws, and `free()` on it is a safe no-op. The `tsv` bin does this automatically, so a file that overflows is one per-file error and the rest of the run formats normally.

### Worker pools

To run tsv across threads, compile once and share: the main entry exports `wasm_module`, the compiled `WebAssembly.Module` behind its exports, and the `@fuzdev/tsv-wasm/worker` subpath is the root's API without the import-time initialization — so a worker calls `init_sync({module: wasm_module})` on the module handed to it (`workerData` or `postMessage`) instead of reading and compiling the WASM again. Compiled code is shared across isolates, so no worker pays for a second compile. The `tsv` bin above uses exactly this. `wasm_module` is the Node/Bun entry's alone — that entry is the one that compiles at import — so in a browser Worker call `await init()` instead, or `postMessage` a `WebAssembly.Module` you compiled yourself. [`@fuzdev/tsv-format-wasm`](https://www.npmjs.com/package/@fuzdev/tsv-format-wasm) shows the two-line pattern. `./worker` carries the root's API and no parser; a worker that parses imports `@fuzdev/tsv-wasm/parse` as well, which shares that `init_sync` in a browser but under Node and Bun initializes from the package's own `.wasm` (a second compile) rather than the handed module.

### Stripping types

`strip_typescript(source)` turns TypeScript into JS by blanking every type to whitespace — no transform, no sourcemap: every surviving character keeps its line and UTF-16 column, so a stack trace through the JS points at the TypeScript. The output is never longer than the input, line terminators are kept verbatim, and a type-free source comes back unchanged. Where blanking alone would let the next line continue the statement, one `;`, `(` or `)` takes a blanked character's place.

It never throws for what it finds in the source. It returns `{ok: true, code}`, or `{ok: false, error}` where `error.kind` says why:

- `'parse'` — the source does not parse: the error a `parse_typescript` of it returns at the goal the error belongs to;
- `'too_deep'` — the source nests past tsv's depth limits ([above](#errors-and-depth-limits));
- `'refused'` — the source holds TypeScript that type blanking cannot erase: `error.construct` names it (`'enum'`, `'value_namespace'`, `'parameter_property'`, `'import_equals'`, `'export_equals'`, `'type_assertion'` for `<T>x`, `'assertion_grouping'` for an `as` / `satisfies` whose removal would regroup its expression, or `'abstract_class_body'` for an `abstract` class as the lone body of an `if`, a loop or a `with`), `start`/`end` and `loc` give its span in the AST's coordinates, `message` says it on one line, and `frame` shows the line and a caret.

```typescript
import {strip_typescript} from '@fuzdev/tsv-wasm';

const result = strip_typescript('const total: number = add(1, 2) as number;\n');
if (result.ok) {
	result.code; // 'const total         = add(1, 2)          ;\n'
} else if (result.error.kind === 'refused') {
	console.error(result.error.construct, result.error.loc.start);
} else {
	console.error(`${result.error.message}\n${result.error.frame}`);
}
```

The first six refusals are exactly what TypeScript's `erasableSyntaxOnly` rejects, so a codebase that type-checks under it meets only the last, a rare spelling a pair of parentheses keeps (`a + (b as T) / c`). The one option is `sourceType`, read as `format_typescript` reads it: omitted, the source is a module retried as a script if that fails, so a legacy sloppy script strips as the sloppy script it is; `'script'` or `'module'` is exact. Argument errors are `TypeError`s, as for every export.

### Listing imports

`parse_imports_typescript(source)` and `parse_imports_svelte(source)` list a source's module requests — every static `import`, re-export (`export … from`), dynamic `import(…)` and `import x = require(…)`, in source order — without building an AST for you: the parser runs, and only the records cross into JS. They return `{ok: true, hasModuleSyntax, records}`, or `{ok: false, error}` for a source that does not parse (the error `parse_typescript` / `parse_svelte` returns for it).

Each record is `{kind, start, end, specifier, typeOnly, phase, attributes}`: `kind` is `'static'`, `'re_export'`, `'dynamic'` or `'import_equals'`; `start`/`end` span the whole request; `specifier` is `{value, start, end}` — the decoded string and the span of its contents, quotes excluded — or `null` for a computed `import(x)`; `typeOnly` is `'statement'` (`import type`), `'specifiers'` (every specifier an inline `type`) or `null`; `phase` is `'source'`, `'defer'` or `null`; `attributes` spans a `with {…}` clause or a dynamic import's options, else `null`. Offsets are UTF-16 code units, in the AST's coordinates. Ambient code (`declare`, overloads) and type positions hold no records. `hasModuleSyntax` says whether the source uses syntax only a module parses (a top-level `import`/`export`, `import.meta`, a top-level `await`) — the module-syntax core of what Node's ESM detection reads. A Svelte component's records come from both `<script>` blocks, in document order.

```typescript
import {parse_imports_typescript} from '@fuzdev/tsv-wasm';

const result = parse_imports_typescript(
	"import type {User} from './user.js';\nconst page = await import(`./pages/${name}.js`);\n"
);
if (result.ok) {
	for (const record of result.records) {
		// 'static' './user.js' 'statement', then 'dynamic' null null
		console.log(record.kind, record.specifier?.value ?? null, record.typeOnly);
	}
}
```

The one option is `sourceType`, TypeScript's alone and read as `strip_typescript` reads it: omitted, the source is a module retried as a script if that fails; `'script'` or `'module'` is exact. Argument errors are `TypeError`s, as for every export.

### File scoping (`IgnoreStack`)

For tooling that needs tsv's exact file scoping, the package also exports the `IgnoreStack` class — the hierarchical `.gitignore` matcher with tsv's `.formatignore`/`.prettierignore` layer, plus tsv's discovery policy (`classify_dir`, `should_format_file`, `is_path_pruned`, `path_shadow_warning`, `excluded_argument_warning`, `unsupported_extension_error`, `unresolvable_root_error`, `shadow_warning`, `prettierignore_outside_repo_warning`, `prettierignore_shadowed_warning`, `gitignore_symlink_warning`); [`@fuzdev/tsv-format-wasm`](https://www.npmjs.com/package/@fuzdev/tsv-format-wasm) documents it with examples.

## Status

The formatters are near production-ready. A long tail of rare bugs remains and APIs may still change; reports are appreciated.

## License

`0BSD AND BSD-3-Clause`: tsv's own code is [0BSD](LICENSE), and the WHATWG named character reference table compiled in is BSD-3-Clause — see [NOTICE](https://github.com/fuzdev/tsv/blob/main/crates/tsv_html/NOTICE), which ships in this package.
