# tsv_wasm

WebAssembly bindings for `tsv`. Three npm packages from one Rust crate via the `format`,
`parse`, `strip` and `imports` cargo features (default = all four):

- `@fuzdev/tsv-format-wasm` — `--no-default-features --features format`, format only
- `@fuzdev/tsv-parse-wasm` — `--no-default-features --features parse`, parse only (the printers
  drop out at link time; bundles `tsv_ast.d.ts`, generated from `tsv_ast_schema.json`, for typed returns)
- `@fuzdev/tsv-wasm` — the default build: format and parse, plus what no subset carries: the
  type strip (`strip_typescript`, the `strip` feature), the import records
  (`parse_imports_typescript` / `parse_imports_svelte`, the `imports` feature) and the `tsv`
  CLI from `npm/cli.js`

Why three: each name stays true for good. A subset is a real subset, built without the other
half's code rather than shipping it unused, and removing an export from a published package
breaks its consumers, while a new package is purely additive. The CLI ships in the full package
only, so the subsets stay plain libraries.

`npm/` is also the source of what the native `@fuzdev/tsv` ships: its facade, its tape decoder,
`locations.js` and `cli.js` are these files, so a change here changes both package sets.

- **The raw exports, the panic hook, the allocator**: read `src/lib.rs`, its module doc first. The
  parse, format and imports bodies are [`tsv_binding`](../tsv_binding/CLAUDE.md)'s macros;
  `strip_typescript`'s is written by hand here and in `tsv_napi`, so change both.
- **The API, its options and its error texts**: read [§The npm
  Facade](#the-npm-facade-options--typed-returns), then `npm/api.js`'s module doc.
- **What a package's entries hold, the patches to the generated glue, the `exports` map**: read
  `scripts/patch_npm_package.ts`. Which facade file rides in which package: `scripts/npm_facade.ts`.
- **The parse wire**: read [../../docs/tape_format.md](../../docs/tape_format.md).
- **The shape of the AST or its types**: read [§TS Type Maintenance](#ts-type-maintenance).
- **The type strip**: read [../../docs/strip.md](../../docs/strip.md).
- **The import records**: read [../../docs/imports.md](../../docs/imports.md).
- **Line and column**: read [§The Span-Only Wire](#the-span-only-wire-and-locations-true), then
  `npm/locations.js`'s module doc.
- **The `tsv` bin**: read [§The CLI](#the-cli-npmclijs).
- **The build commands**: [../../CLAUDE.md §JS Bindings](../../CLAUDE.md#js-bindings); publishing:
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

The raw exports are flat, `(source, source_type?, dialect?)` (the strip's, `(source, source_type?)`). The published surface is a **hand-written JS
facade** over them: `npm/api.js` (the options reader and the format family), with
`npm/api_parse.js`, `npm/api_strip.js` and `npm/api_imports.js` beside it. It is staged verbatim
into the wasm packages by `scripts/patch_npm_package.ts` and into the native `@fuzdev/tsv` by
`scripts/build_napi_packages.ts`, so the two package sets share **one** options reader and one set
of error texts by construction rather than by a parity test.

**Why the reader is JS.** Both package sets need it, and the native one has no WASM to host a
Rust reader — a Rust reader would need a hand restatement in the napi loader plus a parity test.

### Rules of the surface

Every export takes `(source, options?)` with an acorn-style bag:
`parse_<lang>(source, {locations?, sourceType?, dialect?})`, `format_<lang>(source, {sourceType?,
dialect?})`.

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
  produce); the format, strip and imports exports read the same absence differently — see
  [Format Options](#format-options).
- **`dialect`** (`'js'` / `'ts'`, unset meaning `'ts'`) is TypeScript-only too: whether the
  source is read as JS or TypeScript, where one text means different things in the two
  (`f(a<b, c>(d))`). Every TypeScript export but the strip takes it. It does not reach the wire.
- **Unknown keys always error**, whatever their value: a typo like `{locatons: true}` — or
  `{locatons: undefined}` — silently succeeding would hand back the default to a caller who
  believes they asked for more. A supported key explicitly set to `undefined` means that key's
  default — including the TS-only `sourceType` and `dialect` on a language that rejects them, which is what lets
  a caller forward one bag to whichever parser (`npm/cli.js` does). A non-object argument
  errors, arrays included.

The error texts are the facade's own: `read_options` / `read_source` in `npm/api.js`, the two
readers in `npm/locations.js`. A bag's refusals follow one pattern a caller can match on:
`<noun> options must be an object`, `unknown <noun> option '<name>' (…)`,
`<noun> option '<name>' must be …`. The refusal of a set `sourceType` or
`dialect` on Svelte or CSS (`<noun> option 'sourceType' is only supported for TypeScript`) is also
spelled in `tsv_binding`, for the raw exports (`decode_option`): change both.

A refused option value or unknown key is quoted only through `describe_value` / `quote_string`
(`npm/api.js`, restated in `npm/locations.js`), so no raw line break, control, bidi control or
lone surrogate reaches a message. A refused `source` is described by its kind alone (its `typeof`,
or `null`), never echoed; an ill-formed one, by the offset of its first lone surrogate.

**Every argument refusal is a thrown `TypeError`** — the bag's, `read_source`'s (a non-string or
ill-formed source), and `locations.js`'s (a non-string source, a non-object bag or unknown key,
a missing or unknown `language`, an uninferable root, a non-number offset to `position_at`);
**everything a call concludes about the source is a RETURNED result** — `parse_<lang>`, `format_*`
and `strip_*` return `{ok: true, ast | code}`, `parse_imports_*`
`{ok: true, hasModuleSyntax, records}`, and all of them `{ok: false, error}` — so
a caller tells "you called it wrong" (a throw) from "the source doesn't parse" (a result).
`locations.js`'s single lookups add the one `RangeError` (a numeric offset the text doesn't
hold — [the helper](#linecolumn-reconstruction-helper-npmlocationsjs)). An engine failure with no
point (a source over the size cap, a trap) still throws, as itself.

**The engines build the failure and RETURN it**: a plain object, whose shape and kinds are
declared in `npm/facade_error.d.ts`. `'too_deep'` is its own kind because it is a resource bound,
not a verdict on the grammar. `failure_result` in `src/lib.rs` and its namesake in `tsv_napi` set
the same keys in one order, and `read_failure` in `npm/api.js` checks them: change the three
together, and for a new kind follow [`tsv_binding`'s rules](../tsv_binding/CLAUDE.md#rules). Both
engines' results for one input are identical (`scripts/parse_failure_suite.ts` holds both package
suites to one table, the depth refusal and the format refusal included, and the napi suite
compares the two engines directly; `npm run test:bun` runs that table under Bun).

**No overloads**: `tsv_ast.d.ts` declares `loc?` optional on every node, as
estree and acorn's own declarations do, so a caller who passed `{locations: true}` narrows
or `!`s the `ast`.

**The raw exports refuse rather than default.** A caller importing the wasm-bindgen module past
the facade gets a typed error, not a silent `Module` (`TextArg` in `src/lib.rs`).

`strip_and_parse_imports` stays Rust-only.

### The `./parse` entry

**The parse family is its own entry.** In `@fuzdev/tsv-wasm` and the native `@fuzdev/tsv` the root
carries format, the strip, the import records and `IgnoreStack`; `parse_<lang>`, the
`locations.js` helpers, the AST types and the parse family's own option and result types are on
the `./parse` entry, never the root, since its static graph holds the tape decoder
(`npm/tape_decode.js`, generated) — so a process that never parses never loads it.

- **Nothing in the facade defers through `require()`** (gro does not support it; the native
  loader's `createRequire` loads only the `.node` addon), so deferred loading goes through the
  import graph alone, which is why the parse family is a subpath.
- **The format-only package loads no parse code.** `api.js` imports nothing; `api_parse.js`
  imports `api.js`'s reader alone.
- **The import records are not in the parse family**, on purpose: they are the root's, and
  `patch_npm_package.ts` reads the `parse_imports_` prefix ahead of `parse_`.
- **The tape is the parse family's only route**: no package publishes a JSON-wire export (the
  native CLI, the C FFI and the Rust API keep the JSON wire).
- **The decoder never lets a view escape**: it copies every value it builds off the tape and drops
  its views when the decode ends, the failed decode's error included — so a tape need live only
  for the call that made it, which is what lets the WASM export hand over a view of linear memory
  and the native loader reuse one buffer for every tape
  ([../tsv_napi/CLAUDE.md](../tsv_napi/CLAUDE.md) §The npm packages).

The generated entries re-export from wasm-pack's `pkg/` output, the aggregation that the fuz-stack
skill's no-re-exports rule exempts.

### Changing the facade

- **A new language**: a `lang_bindings!` arm reaches the wasm entries with no edit to the patcher,
  which reads the export list from the generated JS. It also needs a declaration in
  `npm/facade_format.d.ts` / `npm/facade_parse.d.ts`; `patch_npm_package.ts` fails the build
  without it.
- **A new strip construct** is added by hand to `CONSTRUCTS` in `npm/api_strip.js`, to
  `StripRefusedConstruct` in `npm/facade_strip.d.ts`, to the lists in `scripts/strip_suite.ts`,
  `scripts/npm_api_strip_test.ts` and `scripts/typecheck_packages.ts`, to `REFUSED_VARIANTS` in
  `benches/js/lib/strip_oracle.ts` (which no gate in `check` holds to the Rust enum), and to the
  table in [docs/strip.md](../../docs/strip.md); one missing from `CONSTRUCTS` is thrown as an engine bug
  instead of returned.
- **Every shipped script is ASCII**, comments included: one character above U+00FF makes V8 hold
  the whole module two bytes per character, on every cold load. Prose in a comment is respelled
  in ASCII; a literal that needs a character spells its `\u` escape. The `///` doc comments of
  `src/lib.rs` follow the rule too, since wasm-bindgen copies them into the glue. Gated with no
  build by `scripts/ascii_sources_test.ts`, on the staged packages by `validate:artifacts`
  ([docs/audits.md §ASCII Scripts](../../docs/audits.md#ascii-scripts-testnode-validateartifacts)).
- **Every published function is named for its export.** `create_format_api` /
  `create_parse_api` define each function under a computed key (`Object.assign(api,
  {[name]: …})`), which names it; an assignment to a computed member (`api[name] = …`)
  does not, and the entries' `export const {…} = create_*_api(…)` destructuring never
  names anything.

## Format Options

The format exports take the **same bag** — `format_<lang>(source, options?)`, read by the
same facade reader — so one package never teaches two calling conventions: a caller
holding a `{sourceType}` bag hands it to a parser or a formatter without branching
(`npm/cli.js` does exactly that on both paths). Format's bag carries only the
TypeScript-only `sourceType` and `dialect` (Svelte `<script>` is always a module, in the language
its `lang` names; CSS has neither), because formatting itself is non-configurable. Under the
facade each is an optional string. Which languages' parse and format exports accept them is
`tsv_binding`'s one `goal_allowed!` tag, for every binding; the facade restates it by hand
(`is_typescript` in `read_options`), so change both.

**An unset `sourceType` is the one key whose default differs between the families.** A parse reads
it as `'module'`. The format, strip and imports exports read it as no goal named: the module
grammar, retried as a script only if that parse *fails* (which error is reported when both fail:
[conformance_test262.md §An unset goal is a fallback](../../docs/conformance_test262.md#an-unset-goal-is-a-fallback)).
That is what lets `format_typescript(source)` with no bag
— an editor's whole call, and what `npm/cli.js`'s path mode asks for, except on a `.mjs` / `.mts`
file, which it names a module — format a legacy sloppy
script (`with`, a leading-zero literal or escape, `await` as a name). A **set** value
is exact, so `{sourceType: 'module'}` refuses one; nothing the module grammar
accepts is ever reinterpreted, and the printer reads no goal, so no output moves.

**`locations` is rejected here, not accepted-and-inert.** It asks for `loc` on a parse tree,
and format emits none — an inert key would let a caller believe a formatter produced something
it does not. The forwarding argument that makes `sourceType` lenient doesn't reach it: nothing
hands a *parse* bag to a format export (`npm/cli.js` builds each bag at its own call site), so the
key is simply unknown, set to `undefined` or not.

## The Option Interfaces

The bags, declared in the facade's `.d.ts`, one per function and named `<Lang><Op>Options` after
it: `SvelteFormatOptions` / `TypeScriptFormatOptions` / `CssFormatOptions`
(`facade_format.d.ts`), `SvelteParseOptions` / `TypeScriptParseOptions` / `CssParseOptions`
(`facade_parse.d.ts`), `SvelteImportsOptions` / `TypeScriptImportsOptions`
(`facade_imports.d.ts`), and `StripOptions` (`facade_strip.d.ts`), bare since the strip is
TypeScript's alone. No bag is bare-named for a family, which would read as the general one.

The header of `npm/facade_format.d.ts` gives the reason for each of these:

- The non-TypeScript bags all declare **`sourceType?: undefined`** and **`dialect?: undefined`**.
  None may be `{}`, and none may omit a key.
- The TypeScript bags are standalone interfaces, **not** `extends` of their base: a settable
  `sourceType` is incompatible with the undefined-only one.
- **Every key spells `| undefined` on top of `?`** — `locations?: boolean |
  undefined`, `sourceType?: 'script' | 'module' | undefined`.

The residual looseness is the usual TypeScript one: excess-property checking
fires on fresh object literals, so a **non-literal** bag with an unknown key
still forwards past the compiler and lands on the runtime's unknown-key error.
That is the intended division of labor, not a gap.

## Shipped Declarations

`npm run typecheck:packages` compiles the staged packages as a consumer does. It is not in `check`
([docs/audits.md §Package-Declaration Check](../../docs/audits.md#package-declaration-check-typecheckpackages)).

- **A facade module's declarations are named apart from it** (`facade_format.d.ts` beside
  `api.js`), and a new module's must be too: `npm/facade_format.d.ts`'s header says why.
- **A name exported by BOTH `tsv_ast.d.ts` and `locations.d.ts` is dropped from the package**
  (TS2308), because `parse.d.ts` star-exports the two. `tsv_ast`
  owns `Position` / `SourceLocation` / `NameLocation` / `NamePosition` (+ every AST
  node type), so `locations.d.ts` must not export any of those — it **imports**
  `Position` / `SourceLocation` for its return types and re-exports neither. Any future
  hand-written `.d.ts` added to the parse packages faces the same rule. The facade's own names are
  re-exported **by name**, which star-export ambiguation can't drop.
- That import resolves only where the two files sit side by
  side, i.e. in a package; in the source tree they don't, so in-repo TypeScript importing
  `locations.js` takes its types from the module's JSDoc, not from this file
  (`benches/js/lib/loc_cross_grade.ts`).
- A relative specifier inside a shipped `.d.ts` must carry the **`.js`** extension
  (`'./tsv_ast.js'`, which TypeScript resolves to `./tsv_ast.d.ts`): extensionless
  is TS2834/TS2835 under `moduleResolution: node16`/`nodenext`, raised from inside
  the package at every consumer without `skipLibCheck`.
- A type the facade declares reaches every wasm entry with no list to keep
  (`facade_type_names` in `scripts/npm_facade.ts`), so the build does not catch one that is missing
  or not exported; the napi loader's hand-written `index.d.ts`
  and `parse.d.ts` are held to the same derived set by `scripts/test_napi_npm.ts`.
- A declaration can also need a **lib** the consumer did not ask for: `patch_npm_package.ts` adds
  the `esnext.disposable` reference the generated classes need, and the wasm packages need
  `lib: dom` or `skipLibCheck`, as their READMEs say.
- `README_format.md`, `README_parse.md` and `README_all.md` ship as each package's `README.md`.
  Their TypeScript and JS blocks (the JS under `checkJs`) compile against the package in the same
  gate, so every one must be a standalone module with its own imports; a block that only compiles
  under Node carries `<!-- typecheck: node -->` on the line above its fence.

## Panic Reporting

A `#[wasm_bindgen(start)]` hook forwards panic messages to `console.error`, because
under the shipped `panic = "abort"` + `strip` a panic reaches the host as a bare
`RuntimeError: unreachable`. The why — and why the `console.error` binding is
hand-rolled rather than a dep — is in the comment above the hook in `src/lib.rs`.

Diagnostic only: the call still traps. What makes the **instance survive** it is
[`tsv_binding`](../tsv_binding/CLAUDE.md#abort-safety-take-and-park)'s take/park.

⚠️ **A stack overflow is the one trap the instance does NOT survive** — a different
trap with a different cause, and take/park has no reach over it: the overflow leaves the shadow
stack pointer where the deep call put it, so **every later call on that instance throws the same
error, in every language and on every entry point**. Only a fresh instance recovers. The parsers'
depth limits are sized so that every accepted input fits both the 1 MiB shadow stack and a V8 main
thread's own stack, cold and with its code tiered up under V8's default tiering, graded by
`npm run test:depth:wasm` ([docs/cli.md §Recursion Depth](../../docs/cli.md#recursion-depth)).
What still overflows is a host stack below those.

**A fresh instance is what the npm packages' `reinstantiate()` export provides**, on all three
variants and every entry; `scripts/patch_npm_package.ts` step 1b patches it into the generated
glue and says how. `npm/cli.js` calls it in `format_one` on any `WebAssembly.RuntimeError`, and
on the `RangeError` V8 raises when a deep call exhausts its native stack first (which strands
the instance too) — in both roles, the sequential path and each pool worker — so one outsized
file costs one honest per-file error instead of poisoning the rest of the run (a stranded
instance reports every later call as `memory access out of bounds`). Consumers that loop over
files on one instance should do the same.

Wasm-backed objects from before the swap (`IgnoreStack`) are invalidated — rebuild them after.
On a stale handle a free is a no-op and a method throws; the patcher's step 1b says why.

## Memory Residency

**An instance keeps what its largest input grew, by design.** Every call parses into the stores
each language crate parks per thread between calls and formats into the parked doc arena, and
each keeps its capacity across its reset (the type strip's edit list and the tape's buffer too) —
the reuse that makes a per-file loop cheap — with no trim or shrink export: that loop is the one a
trim would be paid from. A WebAssembly memory only grows besides, so what the allocator frees
stays the instance's, reused by later calls but never handed back to the host. The release valve
is `reinstantiate()` (above): the old instance's memory goes with it, so a host that has
formatted an outsized input on a long-lived instance can swap in a fresh one after it, as it
would after a trap.

## The Tape Export (`parse_tape_<lang>`)

The AST crosses the JS↔WASM boundary as the tape alone. An object graph built node by node across
the boundary (`serde_wasm_bindgen`) is measurably slower, and no export writes the JSON wire, so
the writers' JSON copies drop out of the bundles at link time.

- **The view it returns is valid until the next call into the instance** — a tape export there
  overwrites the buffer, and any memory growth detaches the view's buffer. A reader decodes it
  synchronously, calling nothing in between, or copies it. `tape_view` in `src/lib.rs` makes the
  view, through the safe typed-array constructor: never use the unsafe `Uint32Array::view`.
- **The export is engine plumbing**: `patch_npm_package.ts` names it in `ENGINE_ONLY_PREFIXES`, so
  no published entry re-exports it, though the raw glue carries it.
- **The bench-only `parse_internal_*`** (parse, hand JS nothing) compiles only under the `bench`
  feature, which only the bench's own `deno` / `nodejs` builds pass, and `patch_npm_package.ts`
  refuses a glue that exports it.
- **`js-sys` rides the `parse` feature alone**: the format-only build does not link it, so a
  returned failure is built on a hand-declared `Object` (`PlainObject` in `src/lib.rs`).

## The Span-Only Wire and `{locations: true}`

Every parse export emits **one wire, span-only**: the AST with `start`/`end` (UTF-16
code-unit offsets) on every node and no per-node `loc` (Svelte also no `name_loc`) —
the same on every binding (`tsv_napi`, `tsv_ffi`). Line and column are a pure function of an
offset and the source, so `loc` is a **view**: `{locations: true}` has the tape decoder build it
as it builds each record, so no second walk runs
([../../docs/tape_format.md §Decoding](../../docs/tape_format.md#decoding)).
The line rules are stated once in JS, in the internal `npm/locations_core.js`, which the decoder
and `npm/locations.js` (below) both import. The
`loc`-bearing JSON form is Rust-only (`JsonOptions::locations` in each language crate, behind
the opt-in `locations` cargo feature no binding enables), reached by the native CLI's
`tsv parse --locations`, `tsv_debug`, and the corpus tools.

### Line/Column Reconstruction Helper (`npm/locations.js`)

It implements the definition the Rust writers do
([architecture.md §`loc` lines](../../docs/architecture.md#loc-lines-one-rule-per-document)), for
callers holding a tree apart from its parse. Its module doc has the API and the rules; these are
the deliberate parts:

- **There is no per-call single-node form**: one would rebuild the O(source) table per lookup.
- **`create_locator` takes the language required** (types and a runtime throw): a bare source names
  no document, and the language decides the line rule, the BOM, and the Svelte stamping, so a
  default would silently answer for the wrong document.
- **The single lookups check, the walk does not.** `position_at` and `loc_of` refuse an offset the
  text doesn't hold. The whole-tree walk (`reconstruct`, `reconstruct_locations`) checks no node:
  it is the hot path, and it trusts its tree to be a parse of the source — and acyclic, since it
  keeps no visited set (a tree given `parent` back-pointers never finishes; documented, not
  guarded).
- **It imports only `npm/locations_core.js`**, so it restates `api.js`'s source check rather than
  importing it: it is also its own entry point, the `./locations` subpath of every package that
  ships it, where a consumer holding a tree — from disk, another process, the native CLI — reaches
  line/column without loading the engine.

⚠️ **Two implementations of one definition are each other's drift check, not an oracle.**
A definition that is itself wrong makes both halves wrong the same way, and the
cross-grade (`npm run check:loc`) stays green. The outside reference is the canonical parsers' own
`loc`, graded by `corpus:compare:parse` — exactly against acorn for TypeScript, against Svelte
through its cataloged tolerance rows.

## The `./worker` Entry

Every published variant exports two halves of one worker-pool contract, and
neither is obtainable without them: the node entry's **`wasm_module`** (the
compiled `WebAssembly.Module` behind its exports — the `.wasm` file is not an
exports entry, so a consumer cannot reach it) and the **`./worker` subpath**,
which is `browser.js` re-exported under the name a worker reaches for, since Node and Bun resolve
the bare specifier to the auto-init `index.js`.

- **It is an alias, not a second copy of the wrappers**: `export *` keeps it the **same
  module instance**, so `init_sync` there initializes the singleton every other
  import of it observes.
- **It stays `browser.js`**: in the umbrella it carries no parser, and a Node worker that
  imports `./parse` initializes from that entry (a second compile) rather than the handed module.
- **Overlapping inits keep one instance.** Two patches hold it: the glue re-tests `wasm` after its
  load (`scripts/patch_npm_package.ts` step 1b says what goes wrong without it), and the lazy
  entries' `init` shares one in-flight promise across overlapping calls, cleared on failure so a
  later call can retry.
- **Only the package suites exercise the subpath.** `npm/cli.js` uses the pair, but reaches its
  own copy by relative path; `scripts/test_npm.ts` drives a real worker through it by bare
  specifier, out of a temp `node_modules` (the only place the `exports` map is walked the way a
  consumer walks it, conditions included).
- **The declarations are one file per entry**: `index.d.ts` declares `wasm_module`, and
  `browser.d.ts`, which also serves `./worker`, does not, because that entry has no such export.
  Don't merge them; `scripts/patch_npm_package.ts` says why at `shared_dts`.

## Discovery Matcher + Policy (`IgnoreStack`)

The `format` feature exports an `IgnoreStack` class wrapping
`tsv_ignore::IgnoreStack` — tsv's hierarchical, git-faithful matcher — plus the
`tsv_discover` discovery *policy* layered on it (the build-output heuristic +
safety-net pruning). It rides the format-capable packages
(`@fuzdev/tsv-format-wasm`, `@fuzdev/tsv-wasm`) and is absent from the parse-only
package. The JS CLI (`npm/cli.js`), the VS Code extension and the native CLI thus share one
matcher *and* prune decision by construction. What each method answers is its doc comment in
`src/lib.rs`; the policy, [`tsv_discover`](../tsv_discover/CLAUDE.md).

**Every method has a twin on the N-API `IgnoreStack`** (`crates/tsv_napi/src/lib.rs`,
declared in `crates/tsv_napi/npm/index.d.ts`): `npm/cli.js` ships in both packages and
calls the same methods, and `scripts/test_napi_npm.ts` fails on a method one class has and
the other lacks. `npm run check` does not run that suite, and the comparison is skipped when the
staged `@fuzdev/tsv-wasm` is missing or stale, so add the twin in the same edit, then run
`npm run build:npm:all` before `npm run test:napi:npm`. The twins agree on every well-formed
call, but **argument checking is each engine's own**: the class re-exports unwrapped (no facade
reads its arguments), so a wrong-typed argument meets wasm-bindgen's glue on one side and
napi-rs's conversion on the other, which refuse (or coerce) it differently. Nothing relies on
that seam — `npm/cli.js` always passes the declared types — and the `.d.ts` and READMEs say so
rather than promise a shared refusal.

- **The warning and error texts are methods, never re-templated in JS**: they are the native CLI's
  own, and methods rather than free functions so that they ride the class re-export.
- The `is_reincluded` / `negation_under`
  primitives are not exported across the WASM boundary — they're folded inside
  `classify_dir` (on the Rust `tsv_ignore::IgnoreStack` they are `pub` but `#[doc(hidden)]`,
  for `tsv_discover` alone), so JS callers consume the verdict instead of re-deriving the prune decision.
- **The lazy entries export a guarded subclass**, so that `new IgnoreStack()` before `init()` names
  the mistake. What it costs: the name is not one constructor across the entries, so an instance
  from the auto-init `index.js` is not `instanceof` the lazy entries' `IgnoreStack`.
- **Return no class from Rust.** One would be built on the base prototype by the glue's own
  `__wrap` and so fail `instanceof` against the very entry that handed it out — silently, in
  browsers only — which `scripts/patch_npm_package.ts` fails the build on.

## TS Type Maintenance

The wire is described once, in the **AST schema table** `types/tsv_ast_schema.json`, and
`types/tsv_ast.d.ts` is **generated** from it (`scripts/ast_types_gen.ts`): edit the table, never
the `.d.ts`. `npm run ast-schema:update` rewrites the table in its canonical layout and
regenerates the `.d.ts`; `npm run check:ast-schema` (in `check`) fails when either file is not
what that would write. The layout is the generator's (`scripts/ast_schema.ts`), never a JSON formatter's.

**The tape's code is generated from the same table**, by the same two commands
(`scripts/tape_gen.ts`): the JS decoder `npm/tape_decode.js` and the Rust tape tables
`crates/tsv_lang/src/tape/shapes.rs`. Edit neither generated file. Two generated lists feed it
beside the table: `types/tsv_tape_shapes.json`, the fast shapes (`npm run tape-shapes:update`,
from the fixture wire), and `types/tsv_tape_hot.json`, the ones the decoder's loc mode twins
(`npm run tape-hot:update`, from the corpus).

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

1. **Edit the writer site with its site macro.** Both copies — JSON and tape — take the edit,
   since the writer is one body mounted twice.
   - In `tsv_ts` and `tsv_svelte`, keep the JSON literal: `raw!` for a complete one,
     `keyed!(w, "T", ",\"k\":")` for ONE key whose value the next data call writes as a record or
     a list it opens, or a ref, `keyword!` for a keyword value. A header is `node_header!` in
     `tsv_ts`, and `head!`, `open_keys!` or `head_object!` in `tsv_svelte`.
   - In `tsv_css` a site is a token spec with no literal: `raw!(w; key Rule.block)`.
   - **A new optional field also joins the `mask` where its record opens**, with the condition
     under which the site writes it; a release build doesn't check that it did.
   - When each form applies: [../tsv_ts/CLAUDE.md](../tsv_ts/CLAUDE.md) §Distinctives; every form:
     the `write_macros.rs` of the language's crate;
     [../../docs/tape_format.md](../../docs/tape_format.md) §A direct writer.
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

`npm run check:ast-types` has three arms: curated samples typed against the `.d.ts`, the fixtures'
`type` discriminants held to the table, and a cover of the fixtures' field slots typed as the
samples are ([docs/audits.md §Wire-Type Drift Check](../../docs/audits.md#wire-type-drift-check-checkast-types)).
Extend the `samples` array in `scripts/check_ast_types.ts` when a shape wants stating explicitly;
the other two need no maintenance — they follow the fixture tree. A field
typed `unknown` is invisible to the cover, so typing one concretely (`Script.content`
is `Program`, not `unknown`) is what puts a region behind the gate.

⚠️ **A node SVELTE builds is not the acorn node of the same `type`, and the tell — in
Svelte's own wire — is `loc`.** Where Svelte constructs a node instead of handing the
text to acorn, the result carries the acorn discriminator but a different field set —
so it needs its own variant entry and interface rather than reuse, and a position holding
either takes a union. The tell is Svelte's alone: tsv's wire gives every positioned object a `loc`,
these included (each interface types it `loc?`), so on tsv's wire the difference
is the field set, not the `loc`. The ones in the wire, each with its own type, and
the acorn node the last is easily confused with:

| position | shape | why |
| --- | --- | --- |
| shorthand `bind:x` / `class:x` `expression` | `SvelteShorthandIdentifier` | the directive name IS the expression; nothing parsed it, so Svelte writes **no `loc`** |
| `<svelte:element this="div">` `tag` | `SvelteFusedLiteral` | no `loc` in Svelte's wire, and `raw` is Svelte's re-quoted form, not the author's bytes |
| block binding (`{#each xs as x: T}`, `{:then v: T}`) `typeAnnotation` | `SvelteBlockTypeAnnotation` | Svelte builds the wrapper: no `loc` in its wire and no attached comments; the `typeAnnotation` inside is an ordinary acorn type node |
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
A field's `vanilla_acorn` states its presence in every vanilla component the canonical parser
accepts: `absent` for a TypeScript-only field or a decorator list, `always` for the `optional` of
a call or a member. tsv's permissive parser accepts some components that break it. So does a script
labelled TypeScript in such a component, which tsv parses by its label.

## The CLI (`npm/cli.js`)

It mirrors `tsv_cli`'s contract (flags, exit codes, traversal), with zero deps. Its module doc and
[../../docs/cli.md §Binary Structure](../../docs/cli.md#binary-structure) say how the pool, its
per-engine defaults and a worker's engine are chosen.

- **One source for both packages**: the engine comes from `./index.js`, so each copy binds to its
  own package's. The dispatcher that execs the native binary stays in `tsv_napi/npm/bin.cjs`,
  never here.
- **A behavior change is made in both CLIs.** A traversal or ignore case both must agree on goes in
  `tests/discovery/scenarios.json`, which runs through every walker
  ([tsv_discover](../tsv_discover/CLAUDE.md)).
- **The engine import stays dynamic**: a static one is hoisted above the branch that decides how a
  worker binds, and the worker would pay for `./index.js` before it could ask.
- **`parse` alone loads the parse family**, by `await import('./parse.js')`, so a `format` or
  `strip` run loads no parse code.
- **Over N-API, path mode never formats on the main thread**, even at `--jobs 1`: a native stack
  overflow there is a `SIGSEGV` no catch survives, and only a pool worker carries the reserved
  stack (`resolve_route`).
- **Every path it names itself goes through `quote_path`**, a hand restatement of
  `tsv_discover::quote_path`; the binding's warnings arrive quoted.
- **Its help text is a generated region**: edit `crates/tsv_cli/help/*.txt`, then run
  `npm run help:update`.

## Build and Tests

Variant-first output dirs (`pkg/<variant>/<target>/`, gitignored) so builds never clobber
each other.

`npm run check` builds no npm package. Its `test:node` runs the JS here with no engine: the facade
over a fake one (`scripts/npm_api_test.ts` and its strip and imports siblings), `npm/locations.js`
(`scripts/locations_test.ts`), `npm/tape_engine.js` (`scripts/tape_engine_test.ts`) and the patcher
over a synthetic build (`scripts/patch_npm_package_test.ts`). Its `check:loc` and `check:tape`
grade `npm/locations.js` and the decoder against the Rust writers over the fixtures. After a change to `npm/`,
`src/lib.rs` or `scripts/patch_npm_package.ts`, also run `npm run test:npm`,
`npm run test:npm:parse` and `npm run test:npm:all`, then `npm run test:napi:npm`, since the native
package ships the same facade and `cli.js`. Each has a `:run` form that skips the rebuild and
aborts when the staged package is older than its sources.

The generated `tsv_wasm_bg.wasm.d.ts` is intentionally excluded from the
npm `files` list: it types direct `.wasm` ES-module imports, which the
package shape never uses (bytes via `readFileSync`, URL via `init()`), and
nothing in `tsv_wasm.d.ts` references it — matching blake3's packages.
