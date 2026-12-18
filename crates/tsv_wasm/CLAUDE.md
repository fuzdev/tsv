# tsv_wasm

WebAssembly bindings for `tsv`. Three npm packages from one Rust crate via the `format`,
`parse`, `strip` and `imports` cargo features (default = all four):

- `@fuzdev/tsv-format-wasm` — `--no-default-features --features format`, format only
- `@fuzdev/tsv-parse-wasm` — `--no-default-features --features parse`, parse only (the printers
  drop out at link time; bundles `tsv_ast.d.ts`, generated from `tsv_ast_schema.json`, for typed returns)
- `@fuzdev/tsv-wasm` — the default build: everything — the type strip (`strip_typescript`,
  the `strip` feature) and the import records (`parse_imports_typescript` /
  `parse_imports_svelte`, the `imports` feature), neither of which a subset enables, included —
  plus the `tsv` CLI from `npm/cli.js`

Why three: each name stays true for good. A subset is a real subset, built without the other
half's code rather than shipping it unused, and removing an export from a published package
breaks its consumers, while a new package is purely additive. The CLI ships in the full package
only, so the subsets stay plain libraries.

Package shape, version-of-truth rule, and the `npm run release` / `build:npm:*` commands:
[../../CLAUDE.md §Publishing](../../CLAUDE.md#publishing).

## Package Naming

Every npm name tsv publishes is kebab-case (`@fuzdev/tsv`, `@fuzdev/tsv-wasm`,
`@fuzdev/tsv-format-wasm`, `@fuzdev/tsv-parse-wasm`, `@fuzdev/tsv-<triple>`) — one spelling
with the `tsv-<triple>` release assets and the `fuzdev.tsv-format` VS Code extension (vsce
forbids `_`), and the `-wasm` convention of tsv's Rust-tooling peers. It is the rule for every
`@fuzdev` WASM or native-delivery package (`@fuzdev/blake3-wasm` too). Rust crates (`tsv_wasm`,
`tsv_napi`) and the rest of the `@fuzdev` libraries stay snake_case; crate-derived file names
inside a package (`tsv_wasm.js`, `tsv_wasm_bg.wasm`, `tsv_napi.node`) are internal and follow
the crate.

## The npm Facade: Options & Typed Returns

The raw exports are **flat** — `parse_tape_<lang>(source, source_type?)`,
`format_<lang>(source, source_type?)` (`src/lib.rs`'s `lang_bindings!`), the same shape
`tsv_napi`'s addon takes (its `parse_tape_<lang>` adds an optional `into` buffer —
[../tsv_napi/CLAUDE.md](../tsv_napi/CLAUDE.md) §The npm packages). The published
surface is a **hand-written JS facade** over them: `npm/api.js` (the options reader and
the format family) and `npm/api_parse.js` (the parse family), staged verbatim into every
package by `scripts/patch_npm_package.ts` — and into the native `@fuzdev/tsv` by
`scripts/build_napi_packages.ts`, so the two package sets share **one** options reader and
one set of error texts by construction rather than by a parity test. Each package entry
(`index.js`, `browser.js`, `parse.js`, `parse_browser.js`, the napi loader's `index.js` and
`parse.js`) is a thin adapter: it hands `create_format_api` / `create_parse_api` its engine's
functions (and, in the two packages that carry them, `create_strip_api` / `create_imports_api`) and re-exports the result by name. The wasm entries' export list is extracted
from the generated JS (`scripts/patch_npm_package.ts`), so a language a new `lang_bindings!`
arm adds flows through without an edit here — its declarations do not: a new language also
needs one in `npm/facade_format.d.ts` / `npm/facade_parse.d.ts`, and `patch_npm_package.ts`
fails the build without it.

Every export takes `(source, options?)` with an acorn-style bag:
`parse_<lang>(source, {locations?, sourceType?})`, `format_<lang>(source, {sourceType?})`.

**Casing.** Functions, methods, parameters and string values are snake_case (`format_svelte`,
`IgnoreStack.push_gitignore`, `'value_namespace'`); object **keys** — option bags, results,
error objects, import records — are camelCase, the ESTree/acorn data convention the AST's own
keys follow (`sourceType`, `hasModuleSyntax`, `typeOnly`). A key Svelte's AST originates keeps
Svelte's spelling (`name_loc`). A new key follows this rule rather than the fuz-stack default.

- **`locations`** (default `false`) adds per-node `loc` to the span-only tree — see
  [The Span-Only Wire](#the-span-only-wire-and-locations-true).
- **`sourceType`** (`'script'` / `'module'`) is TypeScript-only — Svelte hard-wires `Module`,
  CSS has no goal — so the other languages reject a set value. Unset, it means `'module'`
  **for a parse** (the wire's `Program.sourceType` is a claim one settled grammar has to
  produce); the format exports and the strip read the same absence differently — see
  [Format Options](#format-options).
- **Unknown keys always error**, whatever their value: a typo like `{locatons: true}` — or
  `{locatons: undefined}` — silently succeeding would hand back the default to a caller who
  believes they asked for more. A supported key explicitly set to `undefined` means that key's
  default — including the TS-only `sourceType` on a language that rejects it, which is what lets
  a caller forward one bag to whichever parser (`npm/cli.js` does). A non-object argument
  errors, arrays included.

The error texts are the facade's own — `read_options` / `read_source` in `npm/api.js`, the two
readers in `npm/locations.js` — and follow one pattern a caller can match on:
`<noun> options must be an object`, `unknown <noun> option '<name>' (…)`,
`<noun> option '<name>' must be …`. A refused option value is described as `(got …)` by one rule (a string single-quoted with JSON's
escapes and clipped past 40 UTF-16 units with a `…`, so no raw line break, control, bidi control
or lone surrogate reaches a message; a number or boolean as written; `null`; `none` for
`undefined`; else its `typeof`); `locations` follows it too. A refused `source` is described by
its kind alone (its `typeof`, or `null`), never echoed; a string source that is not well-formed
UTF-16 is refused too, naming the offset of its first lone surrogate
(`<noun> source must be well-formed UTF-16 (a lone surrogate at offset N)`) — both engines read the source as UTF-8,
whose conversion would silently turn it into U+FFFD. The raw decoders below keep `tsv_binding`'s
own texts (`decode_source_type`, the string-axis decoder both raw engines share), which no
facade call reaches, since the facade grades the source type first.

**Every argument refusal is a thrown `TypeError`** — the bag's, `read_source`'s (a non-string or
ill-formed source), and `locations.js`'s (a non-string source, a non-object bag or unknown key,
a missing or unknown `language`, an uninferable root, a non-number offset to `position_at`);
**everything a call concludes about the source is a RETURNED result** — `parse_*`, `format_*`
and `strip_*` alike return `{ok: true, ast | code}` or `{ok: false, error}` — so
a caller tells "you called it wrong" (a throw) from "the source doesn't parse" (a result).
`locations.js`'s single lookups add the one `RangeError` (a numeric offset the text doesn't
hold — [the helper](#linecolumn-reconstruction-helper-npmlocationsjs)).

**The result's error.** A plain object — no stack captured per failure, structured-clone-able
across a worker — whose span is shaped like a wire node's, its `kind` named from the report's
`ErrorKind` by one table both engines share (`tsv_binding::failure_kind`). A parse failure
(every family) is `{kind: 'parse', message, frame, start, end, loc}`: `message` what went wrong, on one line
(`Error::message`; a line terminator it quotes from the source spelled `<U+XXXX>`), `frame` the
`line:col` header with the excerpted line, then the caret line (`Error::to_report`'s `message` /
`frame` — the Rust `Error`'s full (`{:#}`) text is exactly `` `${message}\n${frame}` ``, the
header printing `loc.start` — [docs/cli.md §Parse errors](../../docs/cli.md#parse-errors));
`start` / `end` the UTF-16 offsets a wire node would carry (`Error::to_report` — a parse error
knows a point, not a span, so `end === start`), and `loc` their `{start: {line, column}, end:
{line, column}}` under the document's line rule, so `loc` is `create_locator(source,
{language}).loc_of(error)`. A format's refusal of a source that parses is `{kind: 'refused',
message, frame, start, end, loc}`, the same shape over the refused character: `format_svelte`
refuses a lone CR inside an in-tag `//` comment, which the format's CR fold would end early
(`tsv_svelte::__private::parse_folded`, an `Error::refusal` — no syntax error, its span the CR);
the strip's refusal is a `'refused'` too, with its `construct` (below). A source past the depth
limits is `{kind: 'too_deep', …}` from every family — located like a parse failure (`end ===
start`), but a resource bound, not a verdict on the grammar, so a caller can tell the two
apart; both CLIs still print it as `Parse error:`, with the parse failure's exit code.

**The engines build it and RETURN it.** A failure the source causes is no exception: each
engine returns `{ok: false, error}` in its product's place — no `Error` constructed, nothing
thrown — built by `failure_result` in either crate (here a hand-declared `#[wasm_bindgen]
extern` `Object` with a constructor and setters, `PlainObject` in `src/lib.rs`, since the
format-only build carries no `js-sys`; in `tsv_napi`, `Object::new` on the injected `Env`),
the two setting the keys in one order. The facade tells product from failure by type: the
product of `format_*` and `strip_*` is a string and of `parse_tape_*` a `Uint32Array`, and a
failure is neither. The success path carries nothing extra: a string export's product is
returned as a `JsValue` string (one decode, as a `String` return costs), a tape as the words
(§The Tape Export), and the facade copies nothing of it. A failure it does copy:
`read_failure` (in `api.js`) checks the failure's shape and hands back the engine's object
rebuilt key for key in the facade's own realm — the N-API addon builds its object in the host's
main realm, which a caller in a `node:vm` context or a vitest vm pool does not share, so without
the copy that caller's `toStrictEqual` and `instanceof Object` would fail. A malformed failure, or a `kind` the export never returns (a refusal
from a parse export, a kind no export names), is thrown as `Error('internal error: the engine
returned neither its product nor a failure', {cause})` — an engine bug, never a result. Both engines' results for
one input are identical (`scripts/parse_failure_suite.ts` holds both package suites to one
table, the depth refusal and the format refusal included, and the napi suite compares the two engines directly;
`npm run test:bun` runs that table under Bun).

Anything else an engine throws passes through as itself, THROWN: the raw engines' own
source-type refusals, a source over the 4 GiB cap (a plain `Error`), a caught panic, a WASM
trap (`RuntimeError`) or stack exhaustion (`RangeError`). A format parses the CR-folded text
through the language's `parse_folded` (`FoldedSource::parse_with`), which maps the error back
onto the caller's source, so it reports the span a parse of that source would.

**The strip family** (`npm/api_strip.js` + `npm/facade_strip.d.ts`, in `@fuzdev/tsv-wasm` and the
native `@fuzdev/tsv` alone — [docs/strip.md](../../docs/strip.md)). `strip_typescript(source,
options?)` returns `{ok: true, code}` or `{ok: false, error}`, `error.kind` `'parse'` or
`'too_deep'` (the error a parse of the source returns at the goal the error belongs to) or
`'refused'` (`construct`,
`message`, `frame`, `start`, `end`, `loc: {start, end}` — the refusal's `Error::to_report`).
Argument misuse is still a `TypeError` (the shared `read_source` / `read_options`, whose `'strip'`
kind takes `sourceType` as a format's does), and an engine failure with no point still throws as
itself. The raw export is `strip_typescript(source, source_type?)` — the flat shape, its unset
source type read as a format reads one (`tsv_binding::Family::Strip`) — returning the code or the
`{ok: false, error}` it built, the refusal's `construct` the construct's snake_case name
(`StripRefusedConstruct::as_str`), which `api_strip.js` checks against the set it knows. `api_strip.js`
imports nothing but `api.js`'s readers, and the patcher stages it into the `all` variant alone.

**The imports family** (`npm/api_imports.js` + `npm/facade_imports.d.ts`, in `@fuzdev/tsv-wasm`
and the native `@fuzdev/tsv` alone — [docs/imports.md](../../docs/imports.md)).
`parse_imports_typescript(source, options?)` and
`parse_imports_svelte(source, options?)` return `{ok: true, hasModuleSyntax, records}` — the
records `tests/fixtures_imports/*/expected.json` pins (under its `imports` key, the Rust
writer's), offsets in UTF-16 units — or `{ok: false, error}`, `error.kind` `'parse'` or
`'too_deep'`. `read_options`' `'imports'` kind takes `sourceType` on
TypeScript alone, as a strip's; Svelte refuses a set one. The raw exports
`parse_imports_<lang>(source, source_type?)` read an unset source type as a strip does
(`tsv_binding::Family::Imports`) and return the records as ONE JSON string
(`tsv_ts::__private::write_imports_json_string`, in the language's `WIRE_COORDINATES`) or the
`{ok: false, error}` they built; the facade `JSON.parse`s the string into the result, the
string's `imports` key handed back as `records`, and a
string that is not JSON is thrown as `Error('internal error: import records serialized to
invalid JSON', {cause})` — an engine bug, never a result. A string, not engine-built objects:
the records would cost a property set per field across the boundary, and a prototype that built
them engine-side measured slower than the string plus the facade's `JSON.parse`. Kept out of
the parse family on purpose — `patch_npm_package.ts` reads the `parse_imports_` prefix ahead
of `parse_`, and `facade_surface_suite.ts` names its noun `imports`. `strip_and_parse_imports`
stays Rust-only.

**Why the reader is JS.** Both package sets need it, and the native one has no WASM to host a
Rust reader — a Rust reader would need a hand restatement in the napi loader plus a parity test.
One shared JS reader is strictly less to drift: it is unit-tested over a fake engine by
`scripts/npm_api_test.ts` (an `npm run test:node` suite, so it gates in `check` with no package
built) — its strip and imports halves by `scripts/npm_api_strip_test.ts` /
`scripts/npm_api_imports_test.ts`, the same way — and exercised through
the real engines by `scripts/test_npm.ts` / `scripts/test_napi_npm.ts`, whose exact-string
tests pin the texts.

**The raw exports refuse rather than default.** A caller importing the wasm-bindgen
module past the facade gets a typed error, not a silent `Module`: `wasm_source_type` in
`src/lib.rs` decodes the optional string through `tsv_binding::decode_source_type`, the decoder
`tsv_napi`'s `napi_source_type` shares — a source type on a goalless language and a value naming
neither goal both throw, in
`tsv_binding`'s words (`invalid sourceType 'sloppy' (expected 'script' or 'module')`), not the
facade's. The argument is a `JsValue`, not an `Option<String>`, because
wasm-bindgen's release glue coerces a wrong-typed string argument rather than refusing it
(a number, boolean or object becomes `""`, an array throws from inside the glue); read off
the `JsValue`, a value that is not a string throws by its kind (`invalid sourceType:
expected a string ('script' or 'module'), got a number`) — where N-API refuses it at its own
conversion. `JsValue` is wasm-bindgen's own, so the format-only build still links no
`js-sys`. No raw export emits the JSON wire: the parse crosses as the tape alone, so no export
reaches the writers' JSON copies and they drop out of every bundle at link time.

**The parse family is its own entry, `./parse`, and `parse_<lang>` takes the tape route.**
In `@fuzdev/tsv-wasm` and the native `@fuzdev/tsv` the root carries format, the strip, the
import records and `IgnoreStack`; `parse_<lang>`, the `locations.js`
helpers and the AST, option and result types are the `./parse` entry's alone (no root
re-export), since its static graph holds the tape decoder (`npm/tape_decode.js`, generated,
[../../docs/tape_format.md](../../docs/tape_format.md)) — so a process that never parses never
loads it. Nothing in the facade defers through `require()` (gro does not support it; the
native loader's `createRequire` loads only the `.node` addon), so deferred loading goes through
the import graph alone, which is why the parse family is a subpath. `parse_<lang>` is `create_parse_api`'s `engine.parse`
built by `npm/tape_engine.js` (`create_tape_parse`) over the raw `parse_tape_<lang>`: on a
`Uint32Array` it decodes the tape — its exact bytes the header's length, against the text the
wire indexes (a Svelte or CSS source less its leading BOM) — into `{ok: true, ast}`, the tree
`JSON.parse` makes of the span-only wire but for acorn's two in-memory literal values, a regex
literal's `RegExp` (`null` where the host refuses it) and a BigInt literal's `bigint`, where
JSON holds `{}` and the digits ([../../docs/tape_format.md §The JS values JSON cannot
hold](../../docs/tape_format.md#the-js-values-json-cannot-hold); stringified with those two
spelled back — `npm/cli.js`'s `wire_value` — it is that wire, byte for byte, what
`npm/cli.js`'s `parse` prints), and passes any other value through for `read_failure`;
a tape whose header names another format version or `SHAPES_HASH` than the decoder's throws an
`Error` starting `tape version skew: ` that names both sides (the engine and the decoder come from
two releases), and any other tape that does not decode throws `Error('internal error: the engine
returned a tape that does not decode', {cause})` — both carrying the decoder's error as `cause`
(`scripts/tape_engine_test.ts`). **The decoder never lets a view escape**: it copies every
value it builds off the tape (a string sliced from the source or from the pool it decoded, a
number read out, a `RegExp` or `bigint` built) and drops its views when the decode ends, the
failed decode's error included — so a tape need live only for the call that made it, which is
what lets the WASM export hand over a view of linear memory and the native loader reuse one
buffer for every tape ([../tsv_napi/CLAUDE.md](../tsv_napi/CLAUDE.md) §The npm packages).
`{locations: true}` decodes the same tape in the decoder's loc
mode ([The Span-Only Wire](#the-span-only-wire-and-locations-true)). The tape is the parse family's only route: no package publishes a JSON-wire export
(the native CLI, the C FFI and the Rust API keep the JSON wire), and the bench's tables pass the
same route (`benches/js/lib/tsv_api.ts`).

The generated wasm entries (`scripts/patch_npm_package.ts`) for the parse-capable variants:
`./parse` is `parse.js` under the `node` condition (it imports `node_init.js`, the
compile-and-`initSync`-at-import module the root's `index.js` re-exports `wasm_module` / `init` /
`init_sync` from, so both entries share one instance) and `parse_browser.js` elsewhere (its
engine calls behind `lazy.js`'s guard — the ready flag, `init` and `init_sync` the root's
`browser.js` re-exports, so one `init()` serves both); one `parse.d.ts` types both. Each
condition also re-exports the root's lifecycle — `init` / `init_sync` from the module that owns
them (`node_init.js` / `lazy.js`) and `reinstantiate` from the glue — so a parse-only consumer
imports it from the path it parses from: the same bindings, never a second copy, and no
`wasm_module` (the Node root's alone, and `parse.d.ts` serves both conditions). These generated
entries are the aggregation over wasm-pack's `pkg/` output that the no-re-exports rule exempts.
The native `@fuzdev/tsv/parse` has none of the three — the lifecycle delta
([../tsv_napi/CLAUDE.md](../tsv_napi/CLAUDE.md) §The npm packages).
`@fuzdev/tsv-parse-wasm`'s root re-exports its `./parse` entry whole (`export *`), so its root
carries the whole parse family and `./parse` is an alias a consumer can swap package names under.
`./worker` stays `browser.js`: in the umbrella it carries no parser, and a Node worker that
imports `./parse` initializes from that entry (a second compile) rather than the handed module.

**The format-only package loads no parse code.** `api.js` imports nothing;
`api_parse.js` imports `api.js`'s reader alone. `@fuzdev/tsv-format-wasm`
ships `api.js` alone — neither `api_parse.js` nor `locations.js` (nor the tape route) is in
its `files`, and its entries — the one-file layout, untouched by the split — import neither
(`scripts/test_npm.ts` asserts both). The parse-only package ships `api.js` too
(`api_parse.js` imports its reader) but not the format declarations.

**Every shipped script is ASCII**, comments included: one character above U+00FF makes V8 hold
the whole module two bytes per character, on every cold load. Prose in a comment is respelled
in ASCII; a literal that needs a character spells its `\u` escape. The `///` doc comments of
`src/lib.rs` follow the rule too, since wasm-bindgen copies them into the glue. Gated with no
build by `scripts/ascii_sources_test.ts`, on the staged packages by `validate:artifacts`
([docs/audits.md §ASCII Scripts](../../docs/audits.md#ascii-scripts-testnode-validateartifacts)).

**Every published function is named for its export.** `create_format_api` /
`create_parse_api` define each function under a computed key (`Object.assign(api,
{[name]: …})`), which names it; an assignment to a computed member (`api[name] = …`)
does not, and the entries' `export const {…} = create_*_api(…)` destructuring never
names anything. Both package suites assert `.name` over every exported function through
one shared row (`scripts/facade_surface_suite.ts`, beside the lone-surrogate refusal), the
node entry's `init` / `init_sync` included (declared there rather than re-exported
under an alias, since the glue's own are `__wbg_init` / `initSync`).

**Typed returns.** The returned error's shape is declared once, `TsvError` in
`npm/facade_error.d.ts` (`kind`, `message`, `frame`, `start`, `end`, `loc`, with the field docs), beside
the parse failure `TsvParseError` and the depth refusal `TooDeepError` that extend it (its own
file, so every package ships them beside whichever family's declarations it carries, each of
which imports them); `FormatRefusedError` and `StripRefusedError` extend it too, adding only
their `kind` (+ `construct`) and what their `end` covers. `TsvError`, `TsvParseError` and
`TooDeepError` are re-exported by name from every entry and from the napi `index.d.ts` and
`parse.d.ts`. The published declarations are the facade's hand-written
`npm/facade_format.d.ts` (format and its `FormatResult` / `FormatRefusedError`; in the
format-capable packages), `npm/facade_parse.d.ts` (parse, `ParseResult<T>`),
`npm/facade_strip.d.ts` and `npm/facade_imports.d.ts`, re-exported **by name** from
each entry's `index.d.ts` / `browser.d.ts` — the parse half from `parse.d.ts`, the `./parse`
entry's (the napi `index.d.ts` / `parse.d.ts` the same way):
`parse_svelte(...): ParseResult<Root>`, `parse_typescript(...): ParseResult<Program>`,
`parse_css(...): ParseResult<StyleSheetFile>`, `format_svelte(...): FormatResult`, and
`format_typescript` / `format_css` `FormatResult<TsvParseError | TooDeepError>` — the generic's
argument narrows the failure to what the formatter returns, only Svelte's refusing a source that
parses (`api.js` grades each formatter's kinds to match). Each result narrows on `ok`, its error
on `kind`.
They are named apart from `api.js` / `api_parse.js` on purpose: they
declare the entries' re-exports, not those modules' own exports (`read_options`,
`create_*_api`), and a `.d.ts` sharing a `.js`'s basename is read as that module's types —
under `moduleResolution: node10`, which ignores `exports`, a deep import of `api.js` would
type-check as the published functions and be `undefined` at runtime.

No overloads: `tsv_ast.d.ts` declares `loc?` optional on every node, as
estree and acorn's own declarations do, so a caller who passed `{locations: true}` narrows
or `!`s the `ast`. `patch_npm_package.ts` fails the build when a published function or option type
has no declaration there. The wasm-bindgen-generated `tsv_wasm.d.ts` types only the raw
module (`source_type: any`, required, from the `JsValue` decoder; an `any` return) — no entry re-exports a function
from it. Their exact option shapes are [The Option Interfaces](#the-option-interfaces).

## Panic Reporting

A `#[wasm_bindgen(start)]` hook forwards panic messages to `console.error`
(**measured at under +0.1% raw and gzipped** on `@fuzdev/tsv-format-wasm`, ~1.3 KB
raw), because under the shipped `panic = "abort"` + `strip` a
panic reaches the host as a bare `RuntimeError: unreachable`. The why — and why
the `console.error` binding is hand-rolled rather than a dep — is in the comment
above the hook in `src/lib.rs`.

Diagnostic only: the call still traps. What makes the **instance survive** it is
[`tsv_binding`](../tsv_binding/CLAUDE.md#abort-safety-take-and-park)'s take/park.

⚠️ **A stack overflow is the one trap the instance does NOT survive** — a different
trap with a different cause, and take/park has no reach over it. The shadow stack is
1 MiB of linear memory (wasm-ld's default `-z stack-size`, placed first so an overflow
walks off address 0 into `memory access out of bounds` rather than quietly over the
data segments), and `__stack_pointer` is a plain mutable global that a trap does not
restore. So the pointer stays where the deep call left it and **every later call on
that instance throws the same error, in every language and on every entry point** —
verified across `format_typescript` / `format_css` / `format_svelte` and the parse
export after one deep `format_typescript`. Only a fresh instance
recovers. The parsers' depth limits are sized for this surface too: the spine units of the
links whose walks spend the most shadow stack (an `as` / `satisfies` assertion, a tagged
template, a link that re-enters the expression printer) are set so every accepted input fits
the 1 MiB shadow stack and a V8 main thread's own stack, cold and with its code tiered up
under V8's default tiering —
graded by `npm run test:depth:wasm` over every shape `tests/depth_limit.rs` generates,
and measured on Node and Bun, main thread and worker
([docs/cli.md §Recursion Depth](../../docs/cli.md#recursion-depth)). What still overflows is
a host stack below those.

**A fresh instance is what the npm packages' `reinstantiate()` export provides.**
wasm-bindgen's `initSync` short-circuits once initialized, so `scripts/patch_npm_package.ts`
patches the hook into the generated glue — the only module that can reach the glue's
module-level `wasm` binding. It swaps in a fresh instance **synchronously** from the retained
compiled `WebAssembly.Module` (no recompile), and because every glue export reads `wasm` at call
time, every already-imported binding follows the swap with no rebind. It rides all three
variants and every entry (the lazy entries re-export it; it self-guards until initialized).
`npm/cli.js` calls it in `format_one` on any `WebAssembly.RuntimeError`, and on the `RangeError`
V8 raises when a deep call exhausts its native stack first (which strands the instance too) — in
both roles, the sequential path and each pool worker — so one outsized file costs one honest
per-file error instead of poisoning the rest of the run (a stranded instance reports every later
call as `memory access out of bounds`). Consumers that loop over files on one instance should do
the same.

Wasm-backed objects from before the swap (`IgnoreStack`) are invalidated — rebuild them after.
The patcher stamps every handle with the instance generation it was minted under (on the object
for `free()`, in the `FinalizationRegistry` held value for the GC callback). Both free paths
no-op on a stale stamp, so a handle from a discarded instance leaks its old bytes instead of
freeing a stale pointer into the fresh instance's allocator; every exported **method** routes
its receiver through the same compare (`__tsv_live`) and throws on a stale one, since its pointer
would otherwise read the fresh memory's unrelated bytes as the object. Handles minted after the
swap free and work normally. (A module-level "has any reinstantiation happened" check is the
wrong shape: a one-way fuse that leaks every handle after the first recovery, fresh ones
included.) Gated by `scripts/test_npm.ts` (the poison-then-recover API contract, staged on a
child process with V8's stack cut to a sliver; and both CLI paths, staged on a copy of the
package whose shadow stack is cut to an eighth — no input the depth limits accept traps the
shipped stack).

## Memory Residency

**An instance keeps what its largest input grew, by design.** Every call parses into the stores
each language crate parks per thread between calls and formats into the parked doc arena, and
each keeps its capacity across its reset (the type strip's edit list too) — the reuse that makes
a per-file loop cheap — with no trim or shrink export: that loop is the one a trim would be paid
from. A WebAssembly memory only grows besides, so what the allocator frees stays the
instance's, reused by later calls but never handed back to the host. The release valve is
`reinstantiate()` (above): the old instance's memory goes with it, so a host that has
formatted an outsized input on a long-lived instance can swap in a fresh one after it, as it
would after a trap.

## The Tape Export (`parse_tape_<lang>`)

The binary parse wire ([../../docs/tape_format.md](../../docs/tape_format.md)) — the AST crosses
the JS↔WASM boundary as nothing else: the raw `parse_tape_<lang>(source, source_type?)` writes
the span-only wire's tape with the language's wire writer, its tape copy (`tsv_binding`'s
`parse_tape!`, the body all three bindings share), and returns a `Uint32Array` **view** of this
instance's linear memory — no copy — or the `{ok: false, error}` every parse export returns. An
object graph built node by node across the boundary (`serde_wasm_bindgen`) is measurably slower,
and no export writes the JSON wire, so the writers' JSON copies drop out of the bundles at link
time. `js-sys` rides the `parse` feature alone; the format-only build does not link it.
The words are the thread's parked tape sink's own buffer (`tsv_binding::tape::with_tape_sink`,
`tape_view` in `src/lib.rs`), the one the tape was written into, so the instance keeps one
tape-sized buffer: the sink is taken for the call and parked back before the view is built
(take and park, so a trap leaves the slot empty, never locked), and the view is made last, by
the safe `js_sys::Uint32Array::new_with_byte_offset_and_length` over `wasm_bindgen::memory()`'s
buffer as it stands after every growth the call made — never the unsafe `Uint32Array::view`. A
`u32` buffer makes the view 4-aligned by type; the tape's exact bytes are its header's length,
the array padded to a whole word.

**The view is valid until the next call into the instance** — a tape export there overwrites
the buffer, and any memory growth detaches the view's buffer. A reader decodes it
synchronously, calling nothing in between, or copies it. The buffer, like the stores and the doc
arena, is parked uncapped ([Memory Residency](#memory-residency)). The export is engine
plumbing: `patch_npm_package.ts` names it in `ENGINE_ONLY_PREFIXES`, so no published entry
re-exports it, though the raw glue carries it. The bench-only `parse_internal_*` (parse, hand JS
nothing) goes further: it compiles only under the `bench` feature, which only the bench's own
`deno` / `nodejs` builds pass, and `patch_npm_package.ts` refuses a glue that exports it.

## Format Options

The format exports take the **same bag** — `format_<lang>(source, options?)`, read by the
same facade reader — so one package never teaches two calling conventions: a caller
holding a `{sourceType}` bag hands it to a parser or a formatter without branching
(`npm/cli.js` does exactly that on both paths). Format's bag carries **one** key, the
TypeScript-only `sourceType` (Svelte `<script>` is always a module; CSS has no goal),
because formatting itself is non-configurable. Everything else is the parse semantics verbatim
([above](#the-npm-facade-options--typed-returns)): unknown keys error, a supported key set to
`undefined` means its default, a non-object argument errors.

**An unset `sourceType` is the one key whose default differs between the two
families.** The facade forwards it unset, and the raw format exports hand that to
`parse_format!` → `parse_ast_for_format!` → `tsv_ts::__private::parse_folded_into` →
`tsv_ts::__private::parse_with_goal_or_fallback_into`:
the module grammar, retried as a script only if that parse *fails* (which error is reported
when both fail: [conformance_test262.md §An unset goal is a fallback](../../docs/conformance_test262.md#an-unset-goal-is-a-fallback)).
That is what lets `format_typescript(source)` with no bag
— an editor's whole call, and `npm/cli.js`'s path mode — format a legacy sloppy
script (`with`, a leading-zero literal or escape, `await` as a name). A **set** value
is exact, so `{sourceType: 'module'}` refuses one; nothing the module grammar
accepts is ever reinterpreted, and the printer reads no goal, so no output moves. The
strip reads an unset value the same way (`tsv_ts::__private::strip_into`, whose walk reads no goal
either). The parse exports unwrap the same unset value to `Module` (see
[../../docs/cli.md §Multi-File Formatting](../../docs/cli.md#multi-file-formatting)).

**`locations` is rejected here, not accepted-and-inert.** It asks for `loc` on a parse tree,
and format emits none — an inert key would let a caller believe a formatter produced something
it does not. The forwarding argument that makes
`sourceType` lenient doesn't reach it: nothing hands a *parse* bag to a format export
(`npm/cli.js` builds each bag at its own call site), so the key is simply unknown. On
`format_svelte`/`format_css`, where no key is settable, the unknown-key error says so —
`unknown format option 'locations' (this export takes no options)`. `sourceType` is the
exception on those two: it matches its own arm first and reports `format option
'sourceType' is only supported for TypeScript`, which is the more useful message and the
reason the key stays leniently `undefined`-tolerant there.

## The Option Interfaces

The bags, declared in the facade's `.d.ts`, one per function and named `<Lang><Op>Options` after
it: `SvelteFormatOptions` / `TypeScriptFormatOptions` / `CssFormatOptions`
(`facade_format.d.ts`), `SvelteParseOptions` / `TypeScriptParseOptions` / `CssParseOptions`
(`facade_parse.d.ts`), `SvelteImportsOptions` / `TypeScriptImportsOptions`
(`facade_imports.d.ts`), and `StripOptions` (`facade_strip.d.ts`), bare since the strip is
TypeScript's alone. No bag is bare-named for a family, which would read as the general one. The
non-TypeScript bags all declare **`sourceType?: undefined`**. None may be `{}`, and
none may omit the key. Two independent reasons:

- **An empty interface guards nothing.** `{}` opts out of *both*
  excess-property checking and weak-type detection, so it accepts every
  non-nullish value: `format_svelte(src, {locatons: false})`,
  `format_svelte(src, 'script')`, `format_css(src, ['script'])` would all
  compile and all throw. That is the one shape where the types are *looser*
  than the runtime rather than stricter. One declared key restores both checks.
  (A parse bag would not be empty without it — it has `locations` — so this reason
  binds the format and imports bags.)
- **Omitting the key breaks forwarding.** `npm/cli.js` builds
  `{sourceType: <maybe undefined>}` and hands it to whichever export rather than
  branching the call, and the runtime reads a `sourceType` set to `undefined` as
  its default even on a language that rejects a *set* value. A bag with a
  `sourceType: undefined` key must therefore type-check on those exports —
  which an omitted key rejects (excess property) and `sourceType?: never` rejects
  under `exactOptionalPropertyTypes`. `undefined` is the spelling that works.

The TypeScript bags are standalone interfaces, **not** `extends` of their base: a settable
`sourceType` is incompatible with the undefined-only one. The assignability that `extends`
would buy (handing a `TypeScriptParseOptions`-typed variable to `parse_svelte`) is unsound
anyway, since it throws the moment `sourceType` is actually set; the only bag that forwards
at runtime is one whose `sourceType` is `undefined`, which is exactly what these shapes
accept.

**Every key spells `| undefined` on top of `?`** — `locations?: boolean |
undefined`, `sourceType?: 'script' | 'module' | undefined`. Same reason as above,
applied to the settable keys: without it,
`format_typescript(src, {sourceType: undefined})` — precisely what `npm/cli.js`
builds when no `--source-type` was passed — fails to type-check under
`exactOptionalPropertyTypes` while working at runtime.

The residual looseness is the usual TypeScript one: excess-property checking
fires on fresh object literals, so a **non-literal** bag with an unknown key
still forwards past the compiler and lands on the runtime's unknown-key error.
That is the intended division of labor, not a gap.

`npm/cli.js` routes `tsv format --source-type` and `tsv parse --source-type` through the same
option; see [../../docs/cli.md §Input Handling](../../docs/cli.md#input-handling).

## The Span-Only Wire and `{locations: true}`

Every parse export emits **one wire, span-only**: the AST with `start`/`end` (UTF-16
code-unit offsets) on every node and no per-node `loc` (Svelte also no `name_loc`) —
the same on every binding (`tsv_napi`, `tsv_ffi`). Line/column is a pure function of an
offset plus the source, so `loc` is a **view**: `{locations: true}` on a `parse_<lang>`
call decodes the span-only tape in the decoder's **loc mode** (`tape_engine.js` hands the
decoder the language; [../../docs/tape_format.md §Decoding](../../docs/tape_format.md#decoding)),
which builds each record's `loc` as it builds the record — acorn-exact for TypeScript — into
the tree `JSON.parse` makes of the Rust `loc` wire (the two JS values aside), key order included: `loc` right after
`end`, a Svelte `name_loc` right after `name`, and Svelte's `character`-bearing positions
re-stamped once the tree is whole. The rules are the reconstruction's (below), stated once in
the internal `npm/locations_core.js` both modules import, so no second walk runs. The
`loc`-bearing JSON form is Rust-only (`JsonOptions::locations` in each language crate, behind
the opt-in `locations` cargo feature no binding enables), reached by the native CLI's
`tsv parse --locations`, `tsv_debug`, and the corpus tools. `npm/cli.js`'s `parse --locations`
stringifies the located tree as its `parse` does, so it is the native CLI's `--locations` output
byte for byte.

### Line/Column Reconstruction Helper (`npm/locations.js`)

`npm/locations.js` (pure JS, no deps, no WASM; it imports only the internal
`npm/locations_core.js` it shares with the decoder) is the reconstruction, shipped so callers
holding a tree apart from its parse don't reimplement the line rules — in every package that
parses, native `@fuzdev/tsv` included: `reconstruct_locations(source, ast, options?)`
(one-shot, adds `loc` to every object carrying `start`/`end`, **mutates in place**;
`options.language` inferred from the root when omitted; the source first, as
`create_locator`'s is, and graded first, so a call in the other order throws on its
non-string source) and `create_locator(source,
{language})` (amortized — builds the line table once and exposes `position_at(offset)` /
`loc_of(node)` / `reconstruct(ast)` over it). There is no per-call single-node form: one
would rebuild the O(source) table per lookup. `create_locator` takes the language
**required** (types and a runtime throw): a bare source names no document, and the language
decides the line rule, the BOM, and the Svelte stamping, so a default would silently answer
for the wrong document.

**The single lookups check, the walk does not.** A locator's `position_at` and `loc_of` throw a
`RangeError` for a numeric offset outside the indexed text (an integer from 0 to its length — the
BOM-elided text for Svelte and CSS) or a `start` after `end`; `position_at` throws a
`TypeError` for an offset that is not a number at all (an argument error, like every other),
while `loc_of` still answers `null` for a value with no numeric `start`/`end` — the same
objects the walk gives no `loc` — reads each offset once, and names a `start`/`end` getter that
throws with a `TypeError` (its error the `cause`), as the option readers do. The whole-tree walk (`reconstruct`,
`reconstruct_locations`) checks no node: it is the hot path, and it
trusts its tree to be a parse of the source — and acyclic, since it keeps no visited set (a
tree given `parent` back-pointers never finishes; documented, not guarded). Argument errors
(a non-string source, a non-object bag or unknown key — the bag read by its own enumerable
keys alone, as `read_options` reads one — the language) are `TypeError`s; the source check restates `api.js`'s `read_source` rather than
importing it, since this module imports nothing but its sibling core. Its key order is its own:
the walk appends `loc` (and `name_loc`) last on each object, so its tree deep-equals a
`{locations: true}` tree without stringifying to the same bytes.

**It is also its own entry point**, the `./locations` subpath of every package that ships
it (`types: './locations.d.ts'`): a consumer holding a tree — from disk, another process, the
native CLI — reaches line/column without loading the engine. Both package suites import
it by bare specifier from a staging that holds no engine (the wasm suite from a copy holding
only the helper, the napi suite from the staging without a platform package).

**It implements the same definition the Rust writers do**, so its result deep-equals the
Rust emitter's loc-bearing wire of the same parse in every language: every object with numeric
`start`/`end` (objects without a `type` included — `options`, `StyleSheet.content`,
comments) gets the line (1-based) and UTF-16 column (0-based) of its own offsets, under one
line-terminator rule per document — ECMAScript's for TypeScript, `\n` alone for a whole
Svelte document and for CSS — with a leading BOM counted for TypeScript and elided for
Svelte and CSS, as each canonical parser does (`tsv_lang::LeadingBom` on the Rust side).
On top of that it restores the Svelte-only fields, each an exact function of a node's span
and type: `name_loc` on elements, attributes and directives, and the `character` field on
the positions Svelte's own template reader creates — a shorthand attribute's identifier, a
snippet name, a simple-identifier block pattern, and an in-tag comment. Both collectors'
comments reach the wire in one key order, so an in-tag comment is told apart by where it
sits: in an element's opening tag (or `<svelte:options>`'s), outside every positioned value
the element holds, and not delimited by a `{` / `(` before it or a `}` / `)` after it — the
gap a `this={/* c */ x}` expression shares with the tag head. Svelte's own `loc` quirks are
reproduced by neither implementation; the corpus comparator grades them as named
tolerances (see [docs/conformance_svelte.md](../../docs/conformance_svelte.md)).

It ships in `@fuzdev/tsv-parse-wasm`, `@fuzdev/tsv-wasm` and the native `@fuzdev/tsv` loader
(`build_napi_packages.ts` stages it there) — every package but the format-only one.
`patch_npm_package.ts` copies it + the hand-written `npm/locations.d.ts` into the
package root and re-exports the functions from the `./parse` entries' parse.js /
parse_browser.js / parse.d.ts (directly, with no init guard — it never touches WASM; the
parse-only root re-exports that entry whole). Its agreement with the Rust writer is gated at
two cadences: `npm run check:loc` (`scripts/check_loc.ts`) deep-equals the two over every
fixture document in `npm run check`, and `corpus:compare:parse`'s loc arm requires it of
every corpus file before grading tsv's `loc` against the canonical parser's. The package
suites grade the wiring — `{locations: true}` deep-equals this reconstruction of the default
parse, in the loc wire's key order (`scripts/loc_key_order.ts`) — and
`scripts/test_napi_npm.ts` holds `cli.js`'s `parse --locations` byte-equal to the native
binary's. The decoder's loc mode is graded against the Rust writer directly by
`npm run check:tape` (every fixture document, by the fast path, the iterative interpreter and
entry-generic records, key order included) and `npm run tape:corpus`. The bench's
`tsv+locations` / `tsv-wasm+locations` rows call `parse_<lang>(source, {locations: true})`
through this facade over the perf corpus, timing what the option costs over the default.

⚠️ **Two implementations of one definition are each other's drift check, not an oracle.**
A definition that is itself wrong makes both halves wrong the same way, and the
cross-grade stays green. The outside reference is the canonical parsers' own `loc`,
graded by `corpus:compare:parse` — exactly against acorn for TypeScript, against Svelte
through its cataloged tolerance rows.

**`.d.ts` export-name constraint.** `parse.d.ts` re-exports both `tsv_ast.d.ts`
(`export type *`) and `locations.d.ts` (`export *`), so a name exported by BOTH is
ambiguated away (TS2308) — silently dropping that name from the package. `tsv_ast`
owns `Position` / `SourceLocation` / `NameLocation` / `NamePosition` (+ every AST
node type), so `locations.d.ts` must not export any of those — it **imports**
`Position` / `SourceLocation` (`import type … from './tsv_ast.js'`) for its return
types and re-exports neither. That import resolves only where the two files sit side by
side, i.e. in a package; in the source tree they don't, so in-repo TypeScript importing
`locations.js` takes its types from the module's JSDoc, not from this file
(`benches/js/lib/loc_cross_grade.ts`). Any future hand-written
`.d.ts` added to the parse packages faces the same rule.

`npm run typecheck:packages`
(`scripts/typecheck_packages.ts`) is the gate: it installs each staged package into a temp
consumer and compiles consumer modules against the merged `.d.ts`, so a collision fails
from both sides — the entry's own TS2308 (graded, since the consumer runs without
`skipLibCheck`), and a consumer import of `Position` from `./locations` that must fail. It
needs the `benches/js` TypeScript, so it runs from `scripts/publish.ts` (Step 6) and on
demand, not in `check` ([docs/audits.md §Package-Declaration Check](../../docs/audits.md#package-declaration-check-typecheckpackages)).

A relative specifier inside a shipped `.d.ts` must carry the **`.js`** extension
(`'./tsv_ast.js'`, which TypeScript resolves to `./tsv_ast.d.ts`): extensionless
is TS2834/TS2835 under `moduleResolution: node16`/`nodenext`, raised from inside
the package at every consumer without `skipLibCheck`. `typecheck:packages` grades that
under `nodenext`, and both package suites also assert it over every declared `.d.ts` — a
regex, not a typechecker, but it runs wherever the suites do, with no TypeScript install
(`scripts/dts_specifiers.ts`, one test both suites register). The facade's functions and
its option and error types are re-exported **by name** from `facade_format.d.ts` /
`facade_parse.d.ts` / `facade_strip.d.ts` / `facade_imports.d.ts` / `facade_error.d.ts`, an
explicit form star-export ambiguation can't drop. The type names are read off those files (`scripts/npm_facade.ts`'s `facade_type_names`), so a type
the facade declares reaches every wasm entry with no list to keep; the napi loader's
hand-written `index.d.ts` and `parse.d.ts` are held to the same derived set by `scripts/test_napi_npm.ts`.

A declaration can also need a **lib** the consumer did not ask for. wasm-bindgen declares
each class's `[Symbol.dispose]()`, which only the `esnext.disposable` lib types, so a
consumer on a plain `es2022` lib without `skipLibCheck` would get TS2550 from inside the
package; `patch_npm_package.ts` prepends `/// <reference lib="esnext.disposable" />` to the
generated `tsv_wasm.d.ts` of every variant whose classes declare it. The entries' own
`init` / `init_sync` / `wasm_module` types name the DOM lib's `RequestInfo`, `Response` and
`WebAssembly`, so the wasm packages type-check under `lib: dom` or `skipLibCheck`, as their
READMEs say (the napi loader declares none of those). `typecheck:packages` grades both
claims: the wasm packages under `es2022` + `dom` — one program per package, so another
package's lib reference cannot stand in — and the napi loader and every `./locations`
subpath under `es2022` alone.

## The `./worker` Entry

Every published variant exports two halves of one worker-pool contract, and
neither is obtainable without them: the node entry's **`wasm_module`** (the
compiled `WebAssembly.Module` behind its exports — the `.wasm` file is not an
exports entry, so a consumer cannot reach it) and the **`./worker` subpath**,
which is `browser.js` re-exported under the name a worker reaches for. A worker
`init_sync({module})`s the module it was handed instead of reading and compiling
the WASM again. V8 keeps a process-wide native-module cache, so a worker that
recompiles the same bytes is not paying full codegen either — but it is paying
module resolution, a redundant read of the whole `.wasm`, and per-isolate setup, which the
handoff skips.

Two reasons the subpath aliases `browser.js` rather than adding a second copy of
the wrappers. It is already exactly the entry a worker wants — lazy `init` /
`init_sync` plus not-initialized guards — and `export *` keeps it the **same
module instance**, so `init_sync` there initializes the singleton every other
import of it observes. What it fixes is reachability: Node and Bun resolve the
bare specifier through the `node` condition, which always lands on the auto-init
`index.js`, leaving the lazy entry unreachable off the browser path.

**Overlapping inits keep one instance.** wasm-bindgen's async init tests its
module-level `wasm` only BEFORE its awaits, so an `init()` overlapping a second `init()`, or
an `init_sync()` run during the fetch/compile, would instantiate a second instance that,
finishing last, silently replaces `wasm` with no generation bump: an `IgnoreStack` minted in
between then reads the other instance's memory and answers wrongly with no stale-handle error.
Two patches close it, one per half: `patch_npm_package.ts` re-tests `wasm` right after the glue's
`await __wbg_load(…)` (keeping whichever instance initialized first; the late one was
never finalized, so nothing references it), and the lazy entries' `init` shares one
in-flight promise across overlapping calls (one compile, cleared on failure so a
later call can retry). `scripts/test_npm.ts`'s `overlapping init` suite reproduces both in a
fresh worker isolate.

`npm/cli.js` is the first consumer (see [Files](#files)), but the pair is public
API, and reaches its own copy by relative path — so the SUBPATH is exercised only
by the package suites: `scripts/test_npm.ts` drives a real worker through it by
bare specifier, out of a temp `node_modules` (the only place the `exports` map is
walked the way a consumer walks it, conditions included). That `./worker` is the same
module instance as `browser.js`, so one `init_sync` through either serves both, rests on
`worker.js` being `export *` from `browser.js`; the same suite pins it, initializing a
fresh worker isolate through `./worker` and calling through `browser.js`.

The declarations are **one file per entry**, and that is what makes
`wasm_module` non-optional where it exists. `index.d.ts` (the Node/Bun entry)
declares it `WebAssembly.Module`; `browser.d.ts` — serving both `browser.js`
and the `./worker` subpath that re-exports it — does not declare it at all,
because neither compiles anything until initialized and neither *has* the
export. A single shared declaration would have to spell it `WebAssembly.Module | undefined` —
worse than inconvenient: it names an export the browser entry does not have, so a bundler build
fails on something the compiler waved through. The `exports` map
therefore nests `types` inside each condition rather than hoisting it.

## Discovery Matcher + Policy (`IgnoreStack`)

The `format` feature exports an `IgnoreStack` class wrapping
`tsv_ignore::IgnoreStack` — tsv's hierarchical, git-faithful matcher — plus the
`tsv_discover` discovery *policy* layered on it (the build-output heuristic +
safety-net pruning). It rides the format-capable packages
(`@fuzdev/tsv-format-wasm`, `@fuzdev/tsv-wasm`) and is absent from the parse-only
package; `tsv_ignore` **and** `tsv_discover` are **optional** deps pulled in by
`format`. The JS CLI (`npm/cli.js`), the VS Code extension and the native CLI thus share one
matcher *and* prune decision by construction. The caller builds it up: `new IgnoreStack()`, then
`push_gitignore(anchor, content)` per discovered `.gitignore` and
`push_formatignore(anchor, content)` per discovered `.formatignore` and, inside a repo,
`push_prettierignore(anchor, content)` per `.prettierignore` a directory reads in its
place (all shallowest-first; `pop_gitignore()`/`pop_override()` to unwind a DFS — override
layers are hierarchical, and the two override pushes match identically, differing only in
the file a warning names), then queries:

- `classify_dir(child_rel, heuristic_active) -> 'descend' | 'prune' | 'prune_warn'` — the shared per-directory verdict (`tsv_discover::classify_dir`:
  safety nets, the build-output heuristic, the matcher). On `'prune_warn'` fetch
  the message via `shadow_warning(dir, loose_root?)`. Typed as that union in both
  packages' declarations: here by `unchecked_return_type` on the `#[wasm_bindgen]`
  method (the Rust return stays a `String`), in the napi `index.d.ts` by hand.
- `should_format_file(child_rel) -> bool` — the per-file verdict (a
  formattable extension and not ignored). Both read the entry's name off `child_rel`'s
  last `/` segment.
- `is_path_pruned(rel) -> bool` — the per-file form of the directory-prune verdict
  for a consumer with **no top-down traversal** (the VS Code extension formats one
  open document at a time). It walks `rel`'s ancestor directories itself and
  reconstructs each level's `heuristic_active` from the stack's own pushed
  `.gitignore` anchors, so it takes no extra arguments; pair it with
  `is_ignored(rel, false)` for the file-level match. (`classify_dir` stays the
  primitive for `npm/cli.js`, which threads `heuristic_active` down a real walk.)
- `path_shadow_warning(rel, loose_root?) -> string | undefined` — the same
  per-file replay's warning: `shadow_warning`'s text for the first ancestor
  `is_path_pruned` stops at, when it was pruned — by the heuristic or by a rule — under
  an override-layer re-include (the `'prune_warn'` a walk would have reached); `undefined`
  for any other prune, or none.
- `excluded_argument_warning(display, rel, is_dir, loose_root?) -> string | undefined` (`is_dir` as the matcher reads it — never for a symbolic link, whatever it points at, as git reads one)
  — the warning for a path an argument named (a file, or a directory root) that an
  ignore file puts out of scope, naming the file whose rule did it; `undefined` when no
  rule excludes the path, and for a named file a `.formatignore`/`.prettierignore` rule
  excludes (skipped quietly). The scope decision is `is_ignored(rel, is_dir)`, which
  `npm/cli.js` gates every named path on alone (the safety nets and the heuristic grade
  no named path). `loose_root` is the format root's display path outside a repo.
- `shadow_warning(dir, loose_root?) -> string | undefined` (naming the file
  holding the re-include it read from the stack), `prettierignore_outside_repo_warning`,
  `prettierignore_shadowed_warning`, and `gitignore_symlink_warning(path)` — the four
  warning templates, beside `unresolvable_root_error(root)`'s traversal error (methods,
  not free functions, so they ride the class re-export; single source of truth
  with the native CLI, never re-templated in JS).
- `unsupported_extension_error(path) -> string | undefined` — the argument error
  for an explicitly named **file** tsv doesn't format, `undefined` when the
  extension is formattable. Also a method for the class-re-export reason, and its
  receiver is likewise unused (an argument check runs before any matcher exists).
  It carries the rendered extension list, so `npm/cli.js` never hand-mirrors
  `FORMATTABLE_EXTENSIONS`.
- `is_ignored(path, is_dir)` — the raw matcher primitive, still exposed for direct
  consumers.

**Every method has a twin on the N-API `IgnoreStack`** (`crates/tsv_napi/src/lib.rs`,
declared in `crates/tsv_napi/npm/index.d.ts`): `npm/cli.js` ships in both packages and
calls the same methods, and `scripts/test_napi_npm.ts` fails on a method one class has and
the other lacks — a suite `npm run check` does not run, so add the twin in the same edit.
The twins agree on every well-formed call, but **argument checking is each engine's own**:
the class re-exports unwrapped (no facade reads its arguments), so a wrong-typed argument
meets wasm-bindgen's glue on one side and napi-rs's conversion on the other, which refuse
(or coerce) it differently. Nothing relies on that seam — `npm/cli.js` always passes the
declared types — and the `.d.ts` and READMEs say so rather than promise a shared refusal.

The string-tag return for `classify_dir` (rather than a wasm-bindgen enum or a
returned struct) needs no `patch_npm_package.ts` change and allocates no JS object
on the common descend path. The `is_reincluded` / `negation_under`
primitives are not exported across the WASM boundary — they're folded inside
`classify_dir` (and stay public on the Rust `tsv_ignore::IgnoreStack`), so
JS callers consume the verdict instead of re-deriving the prune decision.

Unlike the parse exports, the class is emitted as `export class` (not
`export function`); `scripts/patch_npm_package.ts` detects `export class` and
carries it through the package facade alongside the functions — verbatim from the
auto-init `index.js`, and as a **guarded subclass** in the two lazy entries
(`browser.js` and the `./worker` subpath it backs), because a constructor cannot
take the per-call init guard the functions do and `new IgnoreStack()` before
`init()` would otherwise report an opaque `TypeError` from the glue where every
other export names the mistake. The subclass adds the guard and nothing else:
the prototype methods, `free()`, `[Symbol.dispose]`, and the generation stamping
the constructor does are all still the base class's, and so is `instanceof` —
in the direction that is asked. What subclassing costs is the OTHER direction:
the name is no longer one constructor across the entries, so an instance from
the auto-init `index.js` is not `instanceof` the lazy entries' `IgnoreStack`.

Two ways to meet that, and only one is guarded. A class RETURNED from Rust would
be built on the base prototype by the glue's own `__wrap` and so fail the check
against the very entry that handed it out — silently, in browsers only — which
`scripts/patch_npm_package.ts` fails the build on (a second
`FinalizationRegistry.register` site is the tell); no class is returned today.
The other is a consumer importing `.` and `./worker` into ONE thread and
comparing across them, which the subpath exists precisely not to be — a worker
imports it, and a bundler resolves both names to the same module.

The package
suite grades the class per variant under Node (`scripts/test_npm.ts`): absent in parse-only,
and in format/all present, its discovery verdicts called directly.
The wasm-bindgen-generated `tsv_wasm.d.ts` declares the class, so no
`tsv_ast.d.ts` entry is needed (the subclass is assignable to it).

## TS Type Maintenance

The wire is described once, in the **AST schema table** `types/tsv_ast_schema.json`, and
`types/tsv_ast.d.ts` is **generated** from it (`scripts/ast_types_gen.ts`): edit the table, never
the `.d.ts`. `npm run ast-schema:update` rewrites the table in its canonical layout and
regenerates the `.d.ts`; `npm run check:ast-schema` (in `check`) fails when either file is not
what that would write. Plain JSON, so every consumer reads it with nothing new — the Node
generators with `JSON.parse`, `tsv_debug schema_audit` with `serde_json` — named for the `.d.ts`
it sits beside. The layout is the generator's (`scripts/ast_schema.ts`), never a JSON formatter's.

**The tape's code is generated from the same table.** The binary parse wire ([../../docs/tape_format.md](../../docs/tape_format.md)) is the table compiled: `scripts/tape_gen.ts` writes the JS decoder `npm/tape_decode.js` and the Rust tape tables `crates/tsv_lang/src/tape/shapes.rs` from the table plus `types/tsv_tape_shapes.json`, the committed fast-shape list `npm run tape-shapes:update` regenerates from the fixture wire, and `types/tsv_tape_hot.json`, the hot-shape list the decoder's loc mode twins (`npm run tape-hot:update` regenerates it from the corpus); `ast-schema:update` regenerates both generated files and `check:ast-schema` holds them byte-for-byte, so a table edit reaches the tape with no hand step. Edit neither generated file. `npm run check:tape` grades the tape over every fixture document.

**What the table says.** `sections` (the `.d.ts`'s `//` headers, in order) hold three kinds of
item:

- **An entry** per wire node type (`type`), per **named variant** of one (`variant` — a node the
  same `type` names whose key set or field types differ by where it sits: every Svelte-built
  namesake below, `RegexLiteral`, the type-position `TemplateLiteralType`, the positionless
  preceding-HTML comment), and per `type`-less object (`loc`'s `SourceLocation`, a template
  element's `value`, `<svelte:options>`). `interface` names the `.d.ts` interface it generates:
  entries sharing one merge into it — the `type` member the union of their discriminators, a
  member some entry lacks or emits only conditionally optional. `css` marks a node of the CSS
  tree (below a stylesheet root, keyed apart from a JS namesake); `positions` the parent slots
  (`Type.key`) an entry may stand in where its interface admits more (the preceding-HTML
  comment, `Program.leadingComments` alone); `mixin` the comment-attachment interface no wire
  object is graded against; `extends`, `doc` (published, one string per line) and `note`
  (maintainer rationale, never published).
- **Its `fields`, in wire order** — the order the writer emits them in, one order per type.
  Each has a `key`; a `kind` (`type`, `offset`, `loc`, `boolean`, `number`, `string`,
  `strings`, `child`, `list`, `object`, `comments`, `data` for opaque JSON, `null` for a slot
  that is always `null`; several where the value varies); `ts`, the member's `.d.ts` type (an
  `object` or `loc` field's defaults to its `entry`, the `type`-less entry it holds; a comment
  list's is the mixin's; a string-only `keyword` field's is the literal union of its `values`
  (plus `null` when `nullable`), and it takes no `ts` of its own); `presence` (default always;
  `optional` when emitted only conditionally, `locations` on the `loc`-bearing wire alone,
  `absent`) and `vanilla_acorn`, the
  presence in a non-`lang="ts"` component where it differs; `nullable`, `items_nullable` (array
  holes); `string`, the class of a string's text, each a promise a consumer (a decoder) may rely
  on — `own` (its node's own span of the source: graded per value), `slice` (a range of the
  source within the nearest positioned object around it: graded per value), `cooked` (decoded
  from the source — a slice unless decoding changed it, so no per-value promise), `keyword` (one
  of the field's `values`, a closed vocabulary: graded per value, and every value must be met),
  `pooled` (text no span on the wire locates — built by the writer, or read from source the wire
  gives no position for — so it must be carried: graded only as having been seen once that
  way); `values`, a `keyword` field's vocabulary; `ts_only` (a key Svelte's
  `remove_typescript_nodes` deletes, its position tsv's to choose); `character` (a `loc` whose positions may carry `character`); `discriminators` (the
  `type` spellings a `data` field holds as data, not nodes); `js_value`, a `value` whose npm-tree
  form JSON cannot hold, built by the tape decoder as acorn builds it (`regexp`: a `RegExp` of
  the record's `regex`, `null` where the host refuses it, the JSON wire's `{}`; `bigint`: on a
  record carrying `bigint`, `BigInt` of its digits, the JSON wire's digits) — the `ts` types the
  npm form, and no tape byte carries it ([../../docs/tape_format.md §The JS values JSON cannot
  hold](../../docs/tape_format.md#the-js-values-json-cannot-hold)); `doc` and `note`.
- **An alias** — a `.d.ts` union (`Expression`, `FragmentNode`, `CSSSimpleSelector`, `CSSNode`),
  `intersect`-ed with the mixin where every member may carry attached comments.

Changing the wire — the checklist when a writer's emitted shape changes:

1. **Edit the writer site with its site macro**, keeping the JSON literal:
   `raw!` for a complete literal, `keyed!(w, "T", ",\"k\":")` for a stated key whose value the
   next data call writes, `keyword!` for a keyword value, `node_header!` for a header (the
   forms and when each applies: [../tsv_ts/CLAUDE.md](../tsv_ts/CLAUDE.md) §Distinctives, with
   tsv_css's and tsv_svelte's own; [../../docs/tape_format.md](../../docs/tape_format.md) §A
   direct writer). Both copies — JSON and tape — take the edit, since the writer is one body
   mounted twice.
2. **Edit the entry** (or entries, a base and its variants) in `types/tsv_ast_schema.json`:
   the key is exactly what the writer emits, in the order it emits it; a key it emits only
   conditionally takes `presence: optional`, one it never emits is no field. A new
   **child-bearing** key goes where the canonical parser puts it relative to the other
   child-bearing keys — that order is observable to Svelte's walker and to comment attachment
   ([../../docs/conformance_svelte.md](../../docs/conformance_svelte.md) §Key Order); a scalar
   key may go anywhere. A new entry name must be in the table before the tape copy builds.
3. If the field carries positions (`start`/`end`/`loc`/`character`), make sure
   the writer (`ast/convert/write*`) emits them through the document's
   `WirePositions` (each writer's `Ctx::pos` and node-header helpers and
   `JsonWriter::span_start_end*` for offsets, `span_loc` / `loc_field` for `loc`) — a raw byte offset means
   silently untranslated positions on multibyte sources.
4. `npm run ast-schema:update` — regenerates `tsv_ast.d.ts`, the decoder (`npm/tape_decode.js`)
   and the Rust tape tables (`tsv_lang/src/tape/shapes.rs`).
5. `npm run check:tape`; if it reports records outside the fast-shape list (a new optional field
   makes new presence masks), `npm run tape-shapes:update`.
6. `npm run schema:audit` (the writers against the table, over every fixture document on both
   wires — [docs/audits.md §Schema Audit](../../docs/audits.md#schema-audit-schemaaudit)),
   `npm run check:ast-types`, `npm run typecheck:features` (builds each `_tape` alone) and
   `cargo test --workspace`.
7. Before a release: `npm run tape:corpus`, and `npm run tape-hot:update` if it flags the
   hot-shape list.
8. A writer change that could move performance takes the wire-writer A/B
   ([../../docs/performance_method.md](../../docs/performance_method.md) §Gating a wire-writer change) —
   `perf:ab`'s graded rows time no wire write.

`npm run check:ast-types` (in `npm run check`) runs three arms against the generated `tsv_ast.d.ts`
([docs/audits.md §Wire-Type Drift Check](../../docs/audits.md#wire-type-drift-check-checkast-types)):
**(A)** `tsv parse --locations` on curated snippets, each output embedded as a typed literal and
typechecked by `tsc` — excess-property checking catches drift both ways (missing/added fields,
discriminator-string mismatches); **(B)** every `type` discriminant the fixture corpus produces
must name a table entry, or the `customElement` config-data `type:` key a `data` field's
`discriminators` name (read from the table); **(C)** a computed minimal cover of every field SLOT
(`ParentType.key -> ChildType`) in the committed `expected*.json`, typed the same way — graded
against the CANONICAL parser's output (`loc`/`name_loc` stripped) rather than tsv's own, since
`expected.json` is what `fixtures_update_parsed` regenerates from Svelte / acorn-typescript /
`parseCss`.

Extend the `samples` array when a shape wants stating explicitly; arms B
and C need no maintenance — they follow the fixture tree. A field
typed `unknown` is invisible to arm C, so typing one concretely (`Script.content`
is `Program`, not `unknown`) is what puts a region behind the gate.

⚠️ **A node SVELTE builds is not the acorn node of the same `type`, and the tell — in
Svelte's own wire — is `loc`.** Where Svelte constructs a node instead of handing the
text to acorn, the result carries the acorn discriminator but a different field set —
so it needs its own variant entry and interface rather than reuse, and a position holding
either takes a union. The tell is Svelte's alone: tsv's wire gives every positioned object a `loc`,
these included (each interface types it `loc?`), so on tsv's wire the difference
is the field set, not the `loc`. The ones in the wire today, each with its own type, and
the acorn node the last is easily confused with:

| position | shape | why |
| --- | --- | --- |
| shorthand `bind:x` / `class:x` `expression` | `SvelteShorthandIdentifier` | the directive name IS the expression; nothing parsed it, so Svelte writes **no `loc`** |
| `<svelte:element this="div">` `tag` | `SvelteFusedLiteral` | no `loc` in Svelte's wire, and `raw` is Svelte's re-quoted form, not the author's bytes |
| `{@const}` `declaration` | `SvelteConstDeclaration` / `…Declarator` | Svelte builds the wrapper: no `loc` on either in its wire, though the `id` inside has one (from Svelte's own reader, so its `loc` carries `character`) |
| `{const}` / `{let}` `declaration` | the ordinary acorn `VariableDeclaration` | parsed, so `loc` throughout — and unlike `{@const}` it may carry MORE THAN ONE declarator |

The inverse mistake is just as easy: typing one of these as its acorn namesake
compiles until a fixture reaches it. The wire-type gate's fixture-cover arm catches that
where the canonical wire differs; `schema:audit` resolves each object by the union its
position admits, but where both namesakes conform it cannot tell which one an object is.

⚠️ **Comment attachment is a Svelte-only wire fact with a modelling rule.**
`leadingComments` / `trailingComments` (`AttachedComment[]`) are appended by
Svelte's acorn pass, never by `parse_typescript` / `parse_css`, and the
attachment DFS reaches essentially every acorn node. The table lists them on every acorn
entry (`kind: comments`, after every other field — trailing before leading on `Program`, as
Svelte appends them), and the `.d.ts` declares them once as `AcornCommentAttachment` (the
table's `mixin`), applied two ways, which
between them cover every acorn node: **intersected** into the node unions
(`Expression`, `Statement`, `TSType`, `TSTypeElement`), and **extended**
by the acorn interfaces that positions reference directly by name
(`Identifier`, `Property`, `BlockStatement`, `SwitchCase`, …) — the entry's `extends`. A new
acorn node reachable only by name needs the `extends`; the gate is what says so.

The writer emits one module shape in every document; the canonical parsers' two dialects of it
(acorn-typescript's, vanilla acorn's in a non-`lang="ts"` component) are read as that shape at
compare time, never stated in the table ([../../docs/conformance_svelte.md §Module dialect](../../docs/conformance_svelte.md#module-dialect)).
A field's `vanilla_acorn` presence is a TypeScript-only field's `absent` there: the presence a
canonical-accepted vanilla component can show, which tsv's permissive parser can exceed.

## Files

- `src/lib.rs` — WASM bindings (`lang_bindings!` macro, its bodies the `parse_tape!` / `parse_internal!` / `parse_format!` macros shared with the two native bindings via [`tsv_binding`](../tsv_binding/), and the two imports exports' `parse_imports_json!` shared with `tsv_napi`, every export flat `(source, source_type?)`, + `wasm_source_type`, the raw module's source-type decoder; what every export family shares is gated on the private `_internal_exports` feature each family enables) + the wasm32-gated talc `#[global_allocator]` and panic hook
- `src/layout.rs` — the wasm32 layout pins for the types the shipped bundles are most sensitive to (compiled by `typecheck:wasm32`); the one reader of the crate's `tsv_lang` edge
- `types/tsv_ast_schema.json` — the AST schema table: every wire node type and named variant, its fields in wire order (§TS Type Maintenance)
- `types/tsv_ast.d.ts` — TS types GENERATED from the table (`npm run ast-schema:update`), bundled into the parse-capable packages
- `types/tsv_tape_shapes.json` — the tape's fast-shape list, GENERATED from the fixture wire (`npm run tape-shapes:update`)
- `types/tsv_tape_hot.json` — the fast shapes the decoder's loc mode twins, GENERATED from a census of the author's own corpus collections (`npm run tape-hot:update`)
- `npm/tape_decode.js` — the tape decoder, GENERATED from the table, the shape list and the hot-shape list (`npm run ast-schema:update`; docs/tape_format.md); staged into every parse-capable package beside `npm/tape_engine.js`
- `npm/locations_core.js` — the line/column rules `locations.js` and the decoder's loc mode share (the indexed text, the line table and lookup, the Svelte `name_loc` span and the `character` stamps), internal: no entry exports it; staged wherever `locations.js` is (`scripts/npm_facade.ts`'s parse half)
- `npm/tape_engine.js` — the tape route's adapter (`create_tape_parse`): an engine's raw `parse_tape_<lang>` exports decoded into `create_parse_api`'s `engine.parse` table (§The npm Facade); part of `scripts/npm_facade.ts`'s parse half
- `npm/cli.js` — The `tsv` bin shipped in `@fuzdev/tsv-wasm` — mirrors `tsv_cli`'s contract (flags, exit codes, traversal); argv parsed by a transcription of argh's grammar, zero deps. Its `parse` command alone loads the parse family, by `await import('./parse.js')` (`load_parsers`), a file both packages ship, so a `format` or `strip` run loads no parse code.
  - **Pool.** Path mode fans onto `node:worker_threads` behind `--jobs`, spawning **itself** as the worker (`isMainThread` splits the two roles) and claiming work off one `Atomics` cursor. `WORKER_FILE_THRESHOLD` gates the **default** only — a JS pool costs tens of milliseconds to bring up against the native pool's ~50 µs thread spawn. Only on the WASM engine does a width of 1 stay on the main thread: over N-API it is a pool of one worker (`resolve_route`), since a native stack overflow on the main thread is a `SIGSEGV` no catch survives and only a pool worker carries the reserved stack. An explicit `--jobs N` bypasses the threshold at any file count and is held to the native CLI's `4 × logical` ceiling (`clamp_worker_count`, restated by hand, over the same logical count — the affinity mask capped by the cgroup CPU quota, which `cgroup_cpu_quota` transcribes from Rust std because a JS runtime's `availableParallelism()` can leave it out — Node's does where `/proc/self/cgroup` lists a v1 controller first), giving the threshold something to be calibrated against.
  - **Per-engine defaults.** The threshold and `default_jobs` are keyed off the same `wasm_module` export that decides how a worker binds: the crossover and the knee are properties of the engine, not the driver (see [../../docs/cli.md](../../docs/cli.md) §Binary Structure). On WASM the pool peaks at *half* the physical cores, because V8's multithreaded wasm tier-up has claimed the rest before the first worker exists; over the N-API addon, with no compiler thread to compete with, at the core count.
  - **Overflow.** A WASM trap is contained to its file on both roles (`format_one` calls `reinstantiate` on a `WebAssembly.RuntimeError` or a native-stack `RangeError`, see [§Panic Reporting](#panic-reporting)); the `RangeError` arm is feature-detected — the native engine exports no hook and its overflow is process-fatal. Every pool worker reserves the native CLI's `STACK_SIZE` (`WORKER_STACK_SIZE_MB`, gated against `tsv_lang`'s `stack.rs` by `scripts/test_npm.ts`), and the sequential route re-runs a file whose main-thread format hit that `RangeError` in a one-worker pool (`retry_overflowed_files`), so a deep file's verdict does not depend on which route the file count picked — on Node, whose workers honor the reservation (Bun and Deno ignore it; see [../../docs/cli.md §Recursion Depth](../../docs/cli.md#recursion-depth)).
  - **Engine binding.** A worker binds by whether the main thread's `./index.js` exported a `wasm_module`: here it did, so the worker takes it through the [`./worker` entry](#the-worker-entry) and recompiles nothing; in the native package it didn't, so the worker loads the addon. Hence the **dynamic** engine import — a static one is hoisted above the branch, and the worker would pay for `./index.js` before it could ask.
  - **Shared with native.** Also copied into the native `@fuzdev/tsv` by `scripts/build_napi_packages.ts` — one source for both packages (it imports its engine from `./index.js`, so each copy binds to its own package's engine), which the ESM loader bought like `locations.js` below. There it is the *fallback*: the bin is a napi-only dispatcher (`tsv_napi/npm/bin.cjs`) that execs the platform package's real `tsv_cli` binary, deferring to cli.js only when no binary is reachable — the dispatcher deliberately does NOT live in this shared source, so the wasm copy stays byte-identical and can never resolve a sibling-installed native binary.
  - **Path quoting.** Every path it names itself — the `--list` and changed-path lines, `error:` lines, its traversal and argument errors, `parse`'s read failure — goes through its hand restatement of `tsv_discover::quote_path` (a name holding a control character or a double quote is C-quoted as `git ls-files` prints it; the binding's warnings arrive quoted), pinned beside the native rule by `scripts/test_npm.ts` (see [../../docs/cli.md §Multi-File Formatting](../../docs/cli.md#multi-file-formatting))
- `npm/api.js` + `npm/facade_format.d.ts`, `npm/api_parse.js` + `npm/facade_parse.d.ts`, `npm/facade_error.d.ts` (the `TsvError` base shape and the `TsvParseError` every family's result carries) — The hand-written facade every package publishes through: the options reader, the failure readers and the format family, and the parse family with the `{locations: true}` sugar (see [The npm Facade](#the-npm-facade-options--typed-returns), which also says why the declarations are named apart from their modules). Staged verbatim by `patch_npm_package.ts` (`api_parse.js` + `facade_parse.d.ts` into the parse-capable packages only, `facade_format.d.ts` into the format-capable ones) and by `scripts/build_napi_packages.ts` into the native `@fuzdev/tsv` — one source for both package sets. `scripts/npm_facade.ts` owns what both staging scripts share: the facade file table (with `locations.*` and `types/tsv_ast.d.ts` in the parse half), the `./locations` exports entry, and the re-exported type names
- `npm/api_strip.js` + `npm/facade_strip.d.ts` — The facade's strip half (`create_strip_api`, the result object; [The npm Facade](#the-npm-facade-options--typed-returns)), staged into `@fuzdev/tsv-wasm` and the native `@fuzdev/tsv` alone, as `scripts/npm_facade.ts`'s strip family
- `npm/api_imports.js` + `npm/facade_imports.d.ts` — The facade's imports half (`create_imports_api`), staged into the same two packages, as `scripts/npm_facade.ts`'s imports family
- `npm/locations.js` + `npm/locations.d.ts` — Pure-JS line/column reconstruction for the span-only wire; ships in the parse-capable packages, re-exported from the `./parse` entries (`parse.js` / `parse_browser.js`, and `parse.d.ts`) by `patch_npm_package.ts`, and exported alone as the `./locations` subpath. Also copied into the native `@fuzdev/tsv` by `scripts/build_napi_packages.ts` — this file is the single source for both, which is what the napi loader being ESM bought (see [Line/Column Reconstruction Helper](#linecolumn-reconstruction-helper-npmlocationsjs))
- `README_format.md` — Shipped as `README.md` in `@fuzdev/tsv-format-wasm` (copied by `patch_npm_package.ts`)
- `README_parse.md` — Shipped as `README.md` in `@fuzdev/tsv-parse-wasm` (copied by `patch_npm_package.ts`)
- `README_all.md` — Shipped as `README.md` in `@fuzdev/tsv-wasm` (copied by `patch_npm_package.ts`). Each README's TypeScript and JavaScript blocks (```ts / ```typescript / ```js / ```javascript, the JavaScript under `checkJs`) compile against its package in `npm run typecheck:packages`, so every one must be a standalone module with its own imports; a block that only compiles under Node carries `<!-- typecheck: node -->` on the line above its fence
- `pkg/` — Build output (gitignored), `pkg/<variant>/<target>/`

## Build Targets

Variant-first output dirs (`pkg/<variant>/<target>/`) so builds never clobber
each other. Subsets build `--no-default-features --features format|parse`;
the `all` builds use the default features (all four), the bench's two (`pkg/all/deno/`,
`pkg/all/nodejs/`) adding `bench` — the benchmark-only `parse_internal_*` exports the
`-internal` row times, which no published package carries.

| Target | format output dir  | parse output dir  | all output dir  | Command (format / parse / all)                                      |
| ------ | ------------------ | ----------------- | --------------- | ------------------------------------------------------------------- |
| deno   | `pkg/format/deno/` | `pkg/parse/deno/` | `pkg/all/deno/` | `build:wasm:deno` / `build:wasm:parse:deno` / `build:wasm:all:deno` |
| npm    | `pkg/format/npm/`  | `pkg/parse/npm/`  | `pkg/all/npm/`  | `build:npm:format` / `build:npm:parse` / `build:npm:all`            |
| nodejs | —                  | —                 | `pkg/all/nodejs/` | — / — / `build:wasm:all:nodejs` (bench-only)                      |

The `pkg/all/deno` build feeds the Deno benches (it has every export, `bench`'s included); the deno builds —
subsets and `all` — are size-tracked by `binary_sizes.ts`. The `npm` builds are the published
artifacts: a wasm-pack `web`-target build patched by `scripts/patch_npm_package.ts` into the
multi-entry package shape (Node auto-init entry, guarded browser entry, conditional `exports`,
metadata, README, the `reinstantiate` glue hook — plus `cli.js` and the `tsv` bin for the `all`
variant). The npm package itself covers Node/browser/bundler consumers, so there is no
standalone `web`-target build beyond it; the `nodejs`-target `pkg/all/nodejs/` build exists
solely to feed the Node and Bun bench runners (`build:bench:node`).

`npm run test:npm[:parse|:all]` builds the package, runs Node tests against it (the `all`
variant adds CLI subprocess tests), then the parse-failure table under Bun
(`npm run test:bun -- <variant>`, warn-skipped without bun). The `:run` suffix — e.g.
`test:npm:run` — skips the rebuild, as in the publish/CI pipelines, and is freshness-guarded:
`scripts/check_staged_freshness.ts` aborts it when a staged artifact is older than its sources.
`npm run validate:artifacts` checks tight wasm size bounds, each package's third-party
`NOTICE`, and that its scripts are ASCII, all under the same freshness guard, since `pkg/`
is gitignored and a stale bundle sizes exactly as cleanly as a fresh one. Both run in the publish pipeline, followed by
`npm run typecheck:packages`, which compiles the staged packages' declarations as a consumer
does.

The generated `tsv_wasm_bg.wasm.d.ts` is intentionally excluded from the
npm `files` list: it types direct `.wasm` ES-module imports, which the
package shape never uses (bytes via `readFileSync`, URL via `init()`), and
nothing in `tsv_wasm.d.ts` references it — matching blake3's packages.
