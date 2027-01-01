# Architecture

Design decisions and technical rationale for tsv.

## Core Philosophy

tsv is a **multi-tool foundation** for Svelte/TypeScript/CSS—formatter, parser, and future linter and static analysis. Efficient internal manipulation comes first, JSON compatibility second — the inverse of the typical approach, where JSON compatibility drives AST design.

**Optimal artifacts (invariant).** Runtime speed _and_ compiled code size are first-class, non-negotiable goals for **every** shipped artifact. The format-only `@fuzdev/tsv-format-wasm`, first-shipped and most-developed, is the current yardstick but holds no long-term primacy; `@fuzdev/tsv-parse-wasm`, the CLI, and the native N-API binding count just as much. The architecture serves this directly: concrete types end-to-end (no `dyn` dispatch), per-language crates that WASM tree-shakes independently, and unneeded layers excluded at the link level — the printers from parse-only builds, the convert layer from format-only builds (see §"Closed Scope, Open Convention"). Heavier infrastructure for future tools—a CST layer for lint autofix, the analysis tables—must be added as later, feature-gated layers that don't regress this, not as weight in the initial artifacts (see §"Red-Green Trees (Deferred)").

**Safety constraint**: `unsafe_code = "forbid"` at the workspace level — no unsafe Rust in core crates. Only the two native binding crates relax it, both to `"deny"`: `tsv_ffi` (the crate *is* the C ABI boundary and hand-writes the raw-pointer work) lifts it item by item with `#[expect(unsafe_code, reason = "…")]` on each `unsafe fn` and export, and adds `clippy::undocumented_unsafe_blocks` so every block states its `// SAFETY:` invariant; `tsv_napi` hand-writes no unsafe, and `#[napi]`'s generated items carry their own `#[allow(unsafe_code)]`, which overrides `deny`. In both, every other site stays a compile error. Neither can inherit `forbid`, which no inner `allow` or `expect` may override; `tests/lint_parity.rs` pins both relaxations and guards the hand-mirrored tables against drift. A deliberately small dependency set keeps the attack surface and audit burden minimal (authoritative list: `[workspace.dependencies]` in the root `Cargo.toml` — the library/binding externals, the `napi`/`napi-derive`/`napi-build` trio being the N-API carve-out, plus the CLI/debug-only `argh`/`tokio`/`futures-util`/`serde`; the wasm32-only `talc` allocator lives in `tsv_wasm`'s own manifest; purpose table in [CLAUDE.md § Rust Crates](../CLAUDE.md#rust-crates-minimal-deps)). `serde` stays out of every published library crate's normal graph: `tsv_cli` reaches it only through `argh` → `argh_shared`, which carries no `serde_json`; why `serde_json` itself is kept to dev-dependencies and unpublished crates is [audits.md §Published-Graph Dependency Audit](./audits.md#published-graph-dependency-audit-depsaudit).

## Two-AST Design

A single AST cannot optimize for both manipulation and serialization.

### Internal AST (what every tool reads)

- Fast traversal (tight loops, cache-friendly)
- Compact memory (u32 positions, span-identity identifier names)
- Zero serialization overhead
- Rows in per-document stores, reached by typed id through a one-word view ([§Nested AST in Stores](#nested-ast-in-stores-inline-by-value-recursive-edges-by-id))

### Public wire JSON (serialization boundary only)

- The canonical parser's keys and values, in a key order of tsv's own — one per node type, child-bearing keys in the canonical relative order ([conformance_svelte.md §Key Order](./conformance_svelte.md#key-order))
- Plain JSON numbers (byte spans emitted as char / UTF-16 offsets)
- Source-faithful strings (raw slices reconstructed at the boundary)
- Emitted directly by the writer (`ast/convert/`), never an intermediate typed tree

### Solution

```
Parse → Internal AST → [Format, Lint, Analyze]
                          ↓ (only when serializing)
                       __private::convert_ast_json_bytes() → wire JSON (parse_to_json)
                       __private::write_tape() → the tape (the bindings; docs/tape_format.md)
```

Each language crate separates these cleanly:

- `ast` — the internal AST, optimized for manipulation (`ast/mod.rs`, plus submodules)
- `ast/convert` (file or directory) — Emits the public wire JSON directly from
  the internal AST, in one walk (the writer), matching the canonical parser's JSON on the
  span-only wire in every key, value and key presence, in tsv's own key order
  ([conformance_svelte.md §Key Order](./conformance_svelte.md#key-order)); the `loc` wire is a
  superset — §`loc` lines

TypeScript splits its AST types across `ast/`'s submodules (`expressions.rs`, `statements.rs`, `types.rs`, …) and its writer across `convert/write/`, due to complexity. CSS and Svelte define their AST types in `ast/mod.rs` itself, beside a `convert/` directory.

Worked example — the writer emits the wire JSON straight from the clean, semantic internal node, applying the canonical quirks (here, `raw` reconstructed from source):

```rust
// Internal - clean and semantic
struct Literal {
    value: LiteralValue,  // Fully decoded: "test\n" → "test<newline>"
    span: Span,
}

fn write_literal(w: &mut JsonWriter, lit: &Literal, ctx: &Ctx) {
    node_header(w, "Literal", lit.span, ctx);   // "type"/"start"/"end"/"loc"
    // … "value" emitted from lit.value …
    w.raw(",\"raw\":");
    w.string(lit.span.text(ctx.source));      // reconstruct from source
    w.raw("}");
}
```

### Model Fidelity Principle

The internal AST is the **spec-faithful model** every tool reads — the formatter today, and the linter / compiler / type-checker to come. Svelte's parse quirks and prettier's formatting choices live **only at the boundaries**: Svelte-JSON quirks in `ast/convert`, prettier layout choices in the printer. They are never baked into the internal model.

The formatter can absorb looseness; a tool built on a loose model inherits it as wrong answers, and the cost compounds as more tools share the model. So when the spec, Svelte, and prettier disagree, the **model follows the spec**, and each consumer reproduces only the divergences it needs at its own boundary — the public AST matches Svelte's JSON, the printer matches prettier's layout. There is no "prefer prettier if it reads better" carve-out at the model layer; that judgment belongs to the printer, on its output, not to the data every tool shares.

(Worked example: the CSS at-rule prelude. The parser builds a normalized prelude string, but it is printer-facing only — the public `Atrule.prelude` is reproduced source-verbatim at the conversion boundary, so the model stays faithful while the formatter still matches prettier. See [conformance_svelte.md](./conformance_svelte.md).)

## Crate Structure

```
tsv/
├── tsv_lang     # Foundation (Span, Doc, errors, printing utilities)
├── tsv_html     # HTML spec data: named character references (pure functions)
├── tsv_ignore   # gitignore-aware discovery matcher (hierarchical .gitignore + .formatignore/.prettierignore)
├── tsv_discover # file-discovery policy (build-output heuristic + safety-net pruning) over tsv_ignore
├── tsv_ts       # TypeScript parser/formatter (standalone)
├── tsv_css      # CSS parser/formatter (standalone)
├── tsv_svelte   # Svelte parser/formatter (uses tsv_ts + tsv_css)
├── tsv_svelte_compile # experimental Svelte→JS compiler + JS canonicalizer (uses tsv_svelte + tsv_ts + tsv_css; consumed only by tsv_debug and the integration tests)
├── tsv_check    # experimental TypeScript binder/checker, may never ship (uses tsv_ts + tsv_lang; consumed only by tsv_debug)
├── tsv_cli      # Production CLI binary (pure Rust)
├── tsv_debug    # Dev utilities (uses a Node sidecar for JS tools)
├── tsv_binding    # Shared binding substrate: the format path over tsv_lang's per-thread doc arena + the goal axis
├── tsv_ffi      # C FFI bindings
├── tsv_napi     # N-API bindings (Node/Bun native path)
└── tsv_wasm     # WebAssembly bindings
```

`tsv_html` and `tsv_ignore` are independent zero-`tsv_*`-dep leaves (pure
functions). `tsv_discover`, a thin policy layer over `tsv_ignore` alone, owns the
build-output heuristic + safety-net pruning *decision* (the matcher stays a pure
gitignore(5) matcher). Both are consumed by `tsv_cli` directly and by `tsv_wasm` and
`tsv_napi` under their `format` features (the matcher as the `IgnoreStack` class, the
policy as its verdict methods), so the CLI, the WASM CLI, the native npm package, and
the VS Code extension share one matcher *and* one prune decision. `tsv_discover` is
file-*scope* policy — the one sanctioned config carve-out — not a language abstraction
(no `Language` trait, registry, or dispatch), so it doesn't bear on the
closed-scope/open-convention stance below.

### Dependency Graph

```
   tsv_lang (foundation)          tsv_html          tsv_ignore
        ↑                       (no tsv_* deps)    (zero-dep leaf)
   ┌────┴────┐                       │                  ↑
 tsv_ts   tsv_css                    │             tsv_discover
   │         │                       │             (policy layer)
   └────┬────┴───────────────────────┘
        ↓
   tsv_svelte   (depends on tsv_lang, tsv_ts, tsv_css, tsv_html)
        ↑
   ┌───────────┬─────────────┬──────────┬──────────────────┬─────────────────────┐
 tsv_cli     tsv_debug     tsv_ffi    tsv_napi           tsv_wasm
(production) (dev, Node)   (C FFI)    (N-API, Node/Bun)  (browser/Node/Bun)
                ↑
            tsv_check  (experimental TypeScript binder/checker, may never ship —
                        depends on tsv_lang + tsv_ts; consumed ONLY by tsv_debug,
                        so no shipped format/parse artifact links it)
            tsv_svelte_compile  (experimental Svelte→JS compiler + JS canonicalizer —
                        depends on tsv_lang + tsv_ts + tsv_css + tsv_svelte;
                        consumed ONLY by tsv_debug and the integration tests, so no shipped artifact links it)

   tsv_cli, tsv_wasm, and tsv_napi also consume tsv_discover (→ tsv_ignore).
   tsv_ffi, tsv_napi, and tsv_wasm also consume tsv_binding — the shared
   binding substrate: the goal-axis macros and the parse/format
   export bodies built on them, the format body printing into
   tsv_lang's per-thread doc arena (→ tsv_lang under `format`).
```

### Design Rationale

**Independent Consumption** — Use just `tsv_ts` without pulling in Svelte/CSS.

**Compile-Time Isolation** — Cargo prevents circular dependencies. CSS changes don't trigger TypeScript recompilation.

**Clean API Boundaries** — Each language exports `parse_to_json()` / `parse_to_json_with(JsonOptions)`, `format()` and a `Formatter` (`format()` over a doc arena and stores kept warm across calls), over the hidden AST-taking `__private::parse()` and `__private::convert_ast_json_bytes()` / `convert_ast_json_string()` (the span-only wire, which `tsv parse` and `tsv_ffi` emit as JSON and every binding ships as the tape through `__private::write_tape()`; `convert_ast_json_bytes_with_locations` adds `loc`; no shipped crate reads the wire back — `tsv_debug::json` is the one reader). tsv_ts and tsv_css also carry hidden embedding APIs in `__private` (`parse_embedded`, expression formatting, `build_*_doc`) used by tsv_svelte for nested language support.

**Scalability** — New capabilities land as crate additions (`tsv_ffi`, `tsv_wasm`, `tsv_napi`, `tsv_binding`, `tsv_ignore` + `tsv_discover`, the experimental, may-never-ship `tsv_check` / `tsv_svelte_compile`); a linter and a Markdown formatter are possible later crates.

### Closed Scope, Open Convention

tsv commits to a closed scope of languages (TypeScript, CSS, Svelte) but
its architecture is **open by convention at the Rust source/crate
level**. The shape of a "tsv language" is a social contract, not a Rust
trait:

```rust
// public
pub fn parse_to_json(source: &str) -> Result<String, Error>;
pub fn parse_to_json_with(source: &str, options: JsonOptions) -> Result<String, Error>;
pub fn format(source: &str) -> Result<String, Error>;
pub struct Formatter; // many sources on one thread, doc arena and stores kept warm
impl Formatter {
    pub fn new() -> Self;
    pub fn format(&mut self, source: &str) -> Result<String, Error>;
}
// `__private` (hidden; the bindings, the CLI and the dev tooling). `ParsedTs` is the tree with
// its stores, `ParsedTsRef` the tree and the view it reads them through (a `&ParsedTs` converts);
// each language names its own pair (`ParsedCss` / `ParsedCssRef`, `ParsedSvelte` / `ParsedSvelteRef`)
pub fn parse(source: &str) -> Result<ParsedTs, Error>;
pub fn format_ast<'a>(parsed: impl Into<ParsedTsRef<'a>>, source: &str) -> String;
pub fn convert_ast_json_bytes<'a>(parsed: impl Into<ParsedTsRef<'a>>, source: &str) -> Vec<u8>;
pub fn convert_ast_json_string<'a>(parsed: impl Into<ParsedTsRef<'a>>, source: &str) -> String;
pub fn convert_ast_json_bytes_with_locations<'a>(
    parsed: impl Into<ParsedTsRef<'a>>,
    source: &str,
) -> Vec<u8>;
```

`convert_ast_json_bytes` (the span-only wire) and
`convert_ast_json_bytes_with_locations` (the same plus `loc`) are the **sole emission
paths** — every JSON form derives from one of them, the CLI's `--pretty` included (a
linear re-indent of their bytes, never a read). In every language each is a
**writer-mode conversion** (`ast/convert/write*`): one walk of the *internal* AST emits
the wire JSON directly — no typed public tree is ever materialized — with byte→UTF-16
offset translation fused in via `WirePositions` (final char-space positions emitted
directly; ASCII sources pass through byte-space). The output is valid UTF-8 by
construction, and returning bytes lets byte-oriented boundaries skip the O(output)
UTF-8 validation a `String` requires (the wire is several times the source);
`convert_ast_json_string` is the span-only bytes plus that one validation, for `&str`
boundaries (`parse_to_json`).

No language crate reads the wire back: the one `Value` consumer is `tsv_debug` (the
fixture gate, the audits), whose `json` module reads these bytes with serde_json's
recursion limit off — the default of 128 levels refused ~60 nested arrays or ~40 nested
objects the writer emits without trouble.

The span-only wire is the `_with_locations` one minus every line/column object — the
per-node `loc`, plus Svelte's `name_loc` — leaving only `start`/`end` offsets. Every
binding ships it — as JSON from `tsv_ffi`, as the binary tape from all three — and it is `tsv parse`'s default;
the `loc`-bearing form ships through no binding — it is `tsv parse --locations`'s,
`tsv_debug`'s, and the oracle comparison's. Line/column is a pure function of offset
plus source, so the packages derive it consumer-side: `parse_*(source, {locations: true})`
decodes the span-only tape into the `loc`-bearing tree (the decoder's loc mode,
docs/tape_format.md §Decoding), and every package that parses carries a pure-JS
`reconstruct_locations` helper for a tree held apart from its parse — both over one
statement of the rules (`crates/tsv_wasm/npm/locations_core.js`).

Each writer is a faithful emission of the acorn / `parseCss` quirk catalog; the fixture
suite gates the span-only wire against the canonical parser's `expected.json` (its
output with `loc` / `name_loc` stripped) on every fixture, the multibyte and
template-comment ones exercising the fused offset translation and island-scoped
comment attach. tsv_svelte's template-expression comments (outside `<script>`) fuse via
that island-scoped attach, run **online** off the writer's own node opens and closes
(`tsv_ts`'s `CommentAttach`): acorn assigns a node's leading comments at node entry and
its trailing ones after its children — exactly the two moments the writer already has —
and the wire emits both lists at the close, so there is no second pass, no recorded
tree, and no per-node map. `leadingComments` / `trailingComments` serialize in place,
and the walk's child-visit order is the emitted key order *by construction* — acorn's for
every child-bearing key but the TypeScript-only ones, whose position tsv's own key order
chooses ([conformance_svelte.md §Key Order](./conformance_svelte.md#key-order)). `<script>` content, block patterns, `{@const}`/`{const}`/`{let}`
declarations, and `<svelte:options>` fuse the same way; embedded `<style>` children fuse
via `tsv_css`'s `write_css_children`.

There is **no central `Language` trait, no plugin registry, no
language-set enum**. Each language crate (`tsv_ts`, `tsv_css`,
`tsv_svelte`) is self-contained and exports these free functions over
its own concrete types. Cross-crate dependencies exist only where
languages actually integrate — `tsv_svelte` depends on `tsv_ts` and
`tsv_css` because Svelte embeds them, not because of any central
abstraction.

This shape gives both:

- **Optimal artifacts** — concrete types end-to-end, no dyn dispatch,
  inlining works freely, WASM tree-shakes by language. A parse-only
  build (`@fuzdev/tsv-parse-wasm`) excludes printer code at the link level
  because nothing references it, and a format-only build
  (`@fuzdev/tsv-format-wasm`) compiles out the JSON-AST conversion layer via
  the lang crates' `json` feature — build-time selection, not runtime
  feature flags.
- **Convention openness (Rust source level)** — anyone can write a
  `my_org/tsv_html_parse` crate following the same shape, and any
  downstream _Rust_ consumer can `use my_org_tsv_html_parse::parse`
  without central buy-in. The tsv crates are 0BSD-licensed and
  published to crates.io, where third-party crates of the same shape
  can sit alongside the official ones.

  **Caveat**: this property holds at the Rust crate level, not the
  binary level. Users of the published `tsv` CLI or the npm packages
  (the WASM trio and the native `@fuzdev/tsv`) would need to compose
  their own dispatch to wire in a third-party language — the CLI
  matches on file extension over a fixed list, and each binding's
  `lang_bindings!` macro (`tsv_wasm`, `tsv_napi`, `tsv_ffi`) instantiates
  exports for a fixed set of language crates. Both are intentional: the binaries make scope
  commitments that the Rust libraries do not.

**Closing the platform at the Rust level** would mean adding any of:

- A `Language` trait with `dyn` dispatch — costs inlining, adds vtables.
- A central `tsv_ast` crate owning shared public/wire types — inverts
  per-language ownership; every language crate becomes a dependent of
  the central crate. (The wire shape is the AST schema table
  `tsv_ast_schema.json` and the `tsv_ast.d.ts` generated from it, not a Rust type layer; a future typed-as-reader crate
  would be the same inversion to avoid.)
- A `tsv_languages` enum in some core crate — forces editing a central
  place to add a language.

None of these are needed. The CLI dispatches by file extension with a
`match`; each binding crate instantiates concrete per-language exports via
a macro. The supported-language set is a _scope_ decision (living
in those dispatch sites), not a structural one — adding a
tsv-shaped crate to the workspace later requires no edits to existing
language crates.

The npm publish surface (`@fuzdev/tsv-format-wasm`, `@fuzdev/tsv-parse-wasm`,
`@fuzdev/tsv-wasm`, and the native `@fuzdev/tsv` set) groups
artifacts for user ergonomics independent of the Rust workspace shape.

#### Cargo feature surface

`tsv_ts`, `tsv_css`, and `tsv_svelte` each expose a default-on `json`
feature gating the writer (`ast::convert`), the public `parse_to_json` /
`parse_to_json_with` and the hidden span-only `__private::convert_ast_json_bytes` /
`convert_ast_json_string`, and an opt-in `locations` feature (implying `json`) adding
`JsonOptions::locations` and the loc-bearing `__private::convert_ast_json_bytes_with_locations` — its line table exists only under
`tsv_lang`'s `_locations`, so a build without it carries no `loc` writer at all.
`tsv_cli` (`tsv parse --locations`) and `tsv_debug` enable it; no binding does. The
format-only WASM build (`@fuzdev/tsv-format-wasm`) declares its language deps
`default-features = false`, excluding the wire-JSON layer at link time; the
parse-capable builds (`@fuzdev/tsv-parse-wasm` and the full `@fuzdev/tsv-wasm`) opt
in via `tsv_wasm/parse`, which forwards to each language crate's `_tape` (the writer's tape copy, implying `json`); no
export reaches the JSON copy, so it drops at link time.
Conversely the parse-only build omits `tsv_wasm/format`, so the `format_*` exports
and the printers behind them drop at link time. `tsv_wasm` and `tsv_napi` add a
default-on `strip` feature (the `strip_typescript` export over `tsv_ts::strip`) and a
default-on `imports` feature (`parse_imports_typescript` / `parse_imports_svelte` over
`tsv_ts::parse_imports` / `tsv_svelte::parse_imports`), which the subset wasm packages build
without. `tsv_ffi` carries the same
`format`/`parse` pair (default both) and neither, so the native C FFI binding tree-shakes
identically — the benchmark builds
format-only and parse-only `libtsv_ffi` variants to size them
scope-matched against `oxfmt` and `oxc-parser`. Third-party
Rust consumers that only need parse/format can follow the same pattern:

```sh
cargo add tsv_ts --no-default-features   # format + type strip, no wire-JSON parse output
cargo add tsv_ts                          # + `parse_to_json*` (the default `json` feature)
cargo add tsv_ts --features locations     # + the loc-bearing wire (`JsonOptions::locations`)
```

## Foundation Crate (tsv_lang)

Language-agnostic primitives shared across all implementations:

- `Span` — Source positions (u32 for memory efficiency)
- `WireTables` / `WirePositions` — A document's byte→UTF-16 map, and its line table on the `loc` wire
- `Error` — Language-agnostic errors (String-based for flexibility)
- `doc` — **Document builder for Prettier-style formatting**
- `printing` — Shared formatting utilities (string literals, whitespace)
- `OutputBuffer` — Pre-allocated output string building with column tracking
- `config` — `PRINT_WIDTH` / `TAB_WIDTH` / `INDENT` consts, `EmbedContext`, `LayoutMode` (no runtime config)
- `comment` — Comment type and lookup utilities (see Comment Handling below)
- `store` — Row stores named by typed ids (`Store`, `Id`, `Run`, `ListBuf`, `TextPool` / `PoolText`) that every language's AST lives in (see [Nested AST](#nested-ast-in-stores-inline-by-value-recursive-edges-by-id))
- `value_runs` — `value_runs!`, the declaration of a crate's by-value list stores
- `packed` — `PackedF64`, which keeps number-carrying AST enums 4-aligned
- `escapes` — Escape sequence handling
- `source_scan` — Trivia-aware source scanning: the `skip_trivia` cursor + delimiter/keyword/regex finders (used by AST conversion, printers, and the parsers)

See [crates/tsv_lang/CLAUDE.md](../crates/tsv_lang/CLAUDE.md) for the rules a change to it has to keep; each module's doc comment describes the module.

### Shared Foundation Leverage

The doc builder is the formatting engine — the majority of tsv_lang by code volume. Language printers express layout as doc trees; the shared renderer handles width-aware breaking. This means the layout algorithm (group breaking, fill packing, look-ahead fitting) is written once and shared across all three languages.

Printers are most of the language crates' code — inherent to formatting, where layout decisions (when to break, how to indent, where to attach comments, how to handle chains/assignment/ternaries) outnumber parsing decisions, and not a sign of insufficient sharing (see [Sharing Analysis](#sharing-analysis)).

Printer-private analysis functions (parenthesis requirements, expression complexity classification, byte-scanning utilities) were evaluated for extraction to tsv_lang and rejected — most encode layout decisions rather than general AST analysis; see [What Not to Extract](#what-not-to-extract).

Use `cargo run -p tsv_debug metrics` to measure the current shared vs language-specific code distribution.

### Sharing Analysis

What's shared through tsv_lang vs reimplemented per language, and why:

- Lexer (shared: No, should-be: No) — Different token sets, hot path — mode switching adds branches on every character
- Parser (shared: No, should-be: No) — Different grammars, precedence, context sensitivity
- AST types (shared: No, should-be: No) — Different semantics (TypeScript's expression grammar dwarfs CSS's node set)
- AST storage (shared: Yes, should-be: Yes) — One store / id / run substrate (`tsv_lang::store`), each language its own rows
- AST conversion (shared: No, should-be: No) — Language-specific JSON quirks (Svelte compatibility, etc.)
- Escape handling (shared: No, should-be: No) — JS has 7 escape formats, CSS has hex escapes with Svelte quirks
- Doc builder (shared: Yes, should-be: Yes) — Core formatting engine — the largest tsv_lang module, single renderer everywhere
- Comment model (shared: Yes, should-be: Yes) — Detached model with O(log n) lookup, classification, batch helpers
- Width / indent (shared: Yes, should-be: Yes) — Hardcoded as `PRINT_WIDTH` / `TAB_WIDTH` / `INDENT` consts in `tsv_lang::config`
- EmbedContext (shared: Yes, should-be: Yes) — Per-input embedding state for nested formatting (fields: [crates/tsv_lang/CLAUDE.md §Config Types](../crates/tsv_lang/CLAUDE.md#config-types))
- String formatting (shared: Yes, should-be: Yes) — Quote selection, escape swapping, visual width
- Error types (shared: Yes, should-be: Yes) — Error with context enrichment
- Position tracking (shared: Yes, should-be: Yes) — Span (u32), `WireTables`

**Code distribution** (`metrics` groups foundation = `tsv_lang` + `tsv_binding` + `tsv_html` + `tsv_ignore` + `tsv_discover` and languages = `tsv_ts` + `tsv_css` + `tsv_svelte`, counting the experimental compiler/checker and the tooling separately): a small foundation share against a language share several times larger reflects genuine domain complexity, not missing extraction opportunities. The doc builder already factors out the rendering algorithm (the expensive shared part); what remains language-specific is the _formatting decisions_ themselves — when to break, how to indent, where to attach comments — which differ fundamentally between TypeScript, CSS, and Svelte.

### What Not to Extract

Patterns that _look_ duplicated but shouldn't be shared:

- **Lexer utilities** (peek/advance/skip_whitespace): Each lexer's hot loop is different. A shared trait would add vtable indirection on every character for no benefit.
- **Comment collection during parsing**: Each parser collects its own — `tsv_ts` on its stores' comment scratch stack (a `Run<Comment>`), `tsv_svelte` on its own half's (`SvelteOwn::comment_scratch`, merged into a `Run<Comment>`), `tsv_css` into a `Vec<Comment>`. Simple enough that sharing would add abstraction without reducing code.
- **Printer analysis functions** (parenthesis requirements, expression complexity): These encode _layout decisions_ specific to each language. `needs_parens` in tsv_ts is the strongest extraction candidate (relevant to minifiers/transformers too) — but extraction should wait until a second consumer exists.

## Doc Builder System

The `doc` module implements a declarative document builder inspired by prettier's doc.js. Instead of imperatively deciding line breaks, formatters describe document structure and let the renderer decide layout based on print width.

### Core Types (Arena-Based)

Doc nodes live in a contiguous `DocArena`, referenced by `DocId` (a `u32` index), with child lists as `ChildRange` (start index + length) — no per-node heap allocation, no recursive `Drop` traversal. Indices suit the doc tree specifically: it's built once, rendered once, and dropped wholesale. The AST is store-allocated — `Expression`, `Statement` and `TSType` nodes and the payloads too rare to sit inline sit in per-document stores indexed by typed ids (`ExprId`, `StmtId`, `TyId`, one id per payload type), the lists built by value as runs of rows in a store per element type, TypeScript's decoded strings and comments in the same stores, the CSS tree's lists and strings in stores of its own, and the Svelte tree's lists and strings in stores of its own too — see [Nested AST](#nested-ast-in-stores-inline-by-value-recursive-edges-by-id).

```rust
pub enum DocNode {
    Text(DocText),                              // Static, pooled, source-span, or verbatim-span
    MultilineText { span, first_width, literal }, // Pooled multi-line block-comment body (hard or literal breaks)
    Line(LineKind),                             // Normal, soft, hard, literal
    Indent(DocId),                              // Increase indent
    Dedent(DocId),                              // Decrease indent
    AlignRoot { n, contents },                  // Absolute tab level (template-literal root reset)
    Align { n, contents },                      // Sub-tab align(n): literal spaces under useTabs
    Group { contents, expanded_states, keyed, should_break },  // All-or-nothing breaking
    IfBreak { break_doc, flat_doc, group_id },  // Conditional on parent (or a keyed group)
    IndentIfBreak { contents, group_id },  // Conditional indent
    Concat(ChildRange),                         // Sequence
    Fill(ChildRange),                           // Greedy line packing
    WithContext { doc, context },                // Rendering hints
    LineSuffix(DocId),                          // End-of-line content
    LineSuffixBoundary,                         // Flush pending suffixes
    EmbedEnd { run_width, run_breaks, dedent_closer }, // End of an embedded document
    BreakParent,                                // Force parent group to break
    FlushBreak,                                 // Break only the group a pending suffix flushes in
    FlowProbeEnd,                               // Renderer-pushed sentinel (never built by a printer)
    GatedState { probe, contents, admit },      // Conditional-group state admitted by its probe's fit (or measure-only)
}
```

### Key Algorithms

**Group Breaking** — Try flat mode first. If content exceeds print width, break all lines in the group (all-or-nothing).

**Fill Packing** — Pack items left-to-right, breaking only when next item doesn't fit. Used for CSS values, long attribute lists.

**Look-Ahead** — When checking if a group fits, examine what follows. `(longExpr)!.method()` needs to consider the suffix when deciding whether to break.

### Layout cells

Two layout questions are asked of a doc subtree again and again: *does it force a break* (`DocArena::will_break` — the printers ask it while building, and the render's group arm before measuring) and *how wide is it flat* (the fits walk's fast path, which charges a break-free subtree's width without walking it, and the flat write-out, which refuses a doc too wide for the rest of its line). Every node answers both from one `u32` stored beside it in the node store (`NodeStore`'s `cells`), its **layout cell**:

- `LAYOUT_BREAKS_FORCED` — the subtree forces a break (a hard line, a pre-broken group, a `BreakParent`, a multi-line text) and has no flat width;
- `LAYOUT_BREAKS_SOFT` — no flat width, but no forced break either: a line suffix, a suffix boundary, a flush-scoped break, an `if_break` whose flat arm breaks, a format-ignored verbatim slice — nodes the fits walk must visit rather than summarize;
- anything up to `LAYOUT_WIDTH_MAX` — the subtree's break-free flat width.

One value carries both answers because they are not independent: **a forced break implies no flat width**, by induction over the node kinds. `IfBreak` is the one kind where they part — its flat width is its flat arm's, but it never forces a break (it is the consequence of a break decision, not its cause), so a forced break in its flat arm is softened to `SOFT`. The ordering `FORCED > SOFT >` every width is what both readers rely on: `will_break` is `cell == FORCED`, and "has a width" is one unsigned compare, `cell <= LAYOUT_WIDTH_MAX` (a flat write-out compares the root's cell against its budget directly — a sentinel exceeds every budget).

**The cell is computed when its node is built, from its children's cells**, and is final from the start: nodes are append-only, no node is rewritten, and every child exists before its parent. A `Concat` or `Fill` folds its children branch-free (`fold_cells`: a running max and a saturating sum — the max is the answer when it is a sentinel, since `FORCED` outranks `SOFT` as a forced break anywhere forces the whole, and otherwise the sum, clamped below the sentinels); every other kind reads at most one child (`node_cell`: a group, a context or a forwarder takes its contents' cell, a pre-broken group is `FORCED`, …). The arena's `alloc` is `inline(always)`, so each builder, which spells its node's kind, folds the cell computation to that kind's arm. So `will_break` is one load and the fits fast path a load and a compare, with no walk behind either and nothing to fill. The clamp is a correctness requirement, not a nicety: a width that aliased `FORCED` would make `will_break` true of a subtree that does not break.

**Debug builds check every cell against an oracle**: the lazy fill that computes a cell by walking its subtree on first ask, memoized, written independently of the fold (its `Concat` arm short-circuits at the first forced child). The two are the same pure function of the children's cells and the node's fields, so they agree bit for bit at every node; the oracle asserts it after every push and at every read of a cell (`DocArena::debug_assert_layout_cell`), so the fixture suite and the debug fuzz pass run it over every doc they build. The flat write-out's debug walk likewise charges as it goes and asserts it lands on exactly the root's cell.

### DocText: Static, Pooled, SourceSpan, VerbatimSpan

```rust
pub enum DocText {
    Static(&'static str, u16),  // Punctuation, keywords — no allocation
    Pooled(PoolSpan, u16),      // Built text — copied once into the arena text pool at doc-build time
    SourceSpan(Span, u16),      // Verbatim source slice — resolved at print time, no allocation
    VerbatimSpan(Span, u16),    // SourceSpan for a format-ignored JS-level frozen slice — opaque to will_break
}
```

**These four variants are `DocNode`'s niche, and the packing is charged back at every `match`.** `DocNode::Text(DocText)` is the variant a `DocNode` niche-packs into — which is what fits a `DocNode` in 24 B — so `DocText`'s four sub-tags own `DocNode` discriminant values 0..=3, and a switch over the node kind cannot index its jump table until it has folded those four back into one arm (four ALU ops per visit). A profile board cannot see the cost — it lives inside the single source line a board attributes to "the dispatch"; only a disassembly shows it. Two walks peel it off by probing their commonest kinds with `if let` ahead of the dispatch: the `Text` test *is* the fold, so it vanishes and the residual switch is dense. The render loop probes `Concat` then `Text`; the fits walk probes `Text` (also skipping that walk's layout-cell read for a leaf text, whose width is in the node already). Together: cycles −2.09% / wall −1.82% on the largest real corpus, against a second-draw code-layout null of −0.04% / +0.06%, at `instructions:u` −0.29%. The levers differ in kind — the render loop's is a cycles lever with a near-flat instruction channel (what leaves the critical path is a jump-table load feeding an indirect jump); the fits walk's is an instruction lever.

⚠️ The peel is **not** a rewrite to apply at every `match` over a `DocNode`: **it pays only where the peeled kind is the fold's own range.** The same edit in a layout walk whose commonest kind is the container — tagged *above* the fold, so the fold is computed anyway and the probe merely tests the folded index — measured +0.19% instructions / +0.95% cycles and was rejected.

The `u16` is a cached visual width with a single flag bit (`TEXT_WIDTH_NEWLINE_FLAG`): clear, the slot is the single-line width; set, the text holds a newline and the low fifteen bits are its **first** line's width, which the fits walk charges to the current line before treating the newline as ending it (the same reading `MultilineText::first_width` gets). `Pooled`, `SourceSpan`/`VerbatimSpan`, and `Static` text always precompute at build — a real width, or the flagged first-line width — so `fits()` answers from the node alone (never borrowing the pool, and never needing the document source; for `Pooled` only the render loop reads the bytes, through one pool borrow hoisted per render) and `render_text`'s column advance skips its per-text byte scan. For `Static` the precompute is amortized through the arena's direct-mapped static width cache — measured once per *unique* string per arena (the slot is hashed from the static's address, which a position-independent build knows only at load, so the hash does not fold at a call site), never per node (both the per-node eager measure and an inline-pointer→table-index narrowing were measured losses). There is **no exception** — name slices precompute too: deferring a name's width doesn't avoid the scan, only moves it into `render_text`'s column advance (which every emitted name reaches) and the fits path's on-demand measure, and names are ~15% of all doc nodes; measuring them at build is `instructions:u` −0.8…−1.2% across corpora (exactly 0.000% on pure CSS, which emits none). Because the policy has no exception the deferral mechanism is **gone rather than dormant**: no "not computed" sentinel, no on-demand measure in the fits path, and so no `source` parameter anywhere in the fits walk — which is what lets a text's flat width be its [layout cell](#layout-cells), read at construction.

The precompute itself (`pooled_text_width`) is a **search, not a sum**: a plain one-column ASCII slice's width *is* its byte count, so one word-at-a-time pass (`printing::next_width_relevant`) asks only for the first byte that could make the answer anything else — a `\t`, a `\n`, or a non-ASCII byte — and finding none has finished the measurement, with nothing accumulated on the way. Just under 99% of slices never leave that scan; a hit goes to a cold arm that resumes the same scan per tab, answers the newline question ahead of the width one, and hands a non-ASCII slice whole to the grapheme walk. **The correctness of this arithmetic is guarded by an exhaustive equivalence test beside the function and by nothing else**: a width only changes the output once it crosses the print width, so an error on a rare byte leaves every formatted file byte-identical and passes the fixture suite and any size of corpus diff. See [`crates/tsv_lang/CLAUDE.md`](../crates/tsv_lang/CLAUDE.md) and [`docs/performance_method.md`](performance_method.md#a-corpus-cannot-grade-arithmetic).

`Pooled` stores its bytes in the arena-owned text pool (a `String` on `DocArena`, indexed by `PoolSpan { start, len }`), and `MultilineText` bodies live there too — so `DocNode` carries **no drop glue** (`const`-asserted via `needs_drop`), and `DocArena::reset()`/drop free the node store without walking every node to run destructors on the <1% of nodes that would otherwise own `String`s. A printer with a ready-made slice passes it to `text_pooled(&str)`; one that must *assemble* the text streams it through `DocArena::pool_writer()` instead of building a transient `String` — the returned `PoolTextWriter` owns a scratch buffer parked on the arena (capacity retained across uses and `reset()`), holds no pool borrow while open (interleaved arena calls stay correct by construction), and its consume-on-finish `finish_text()`/`finish_multiline_text()` moves the bytes into the pool atomically.

`SourceSpan` stores a `Span` into the document `source` and resolves it to the verbatim slice at print time (against the `source` threaded through the render entry points), so unmodified text — comments, template chunks, already-canonical literals (TS numbers/strings, CSS dimensions), Svelte markup text — emits with **no `String` allocation** and **no lifetime on `DocArena`** (the lifetime-free alternative to borrowing `&'src str` into the doc tree, which would forfeit the cross-file arena `reset()` reuse).

## Parser Architecture

All three parsers are **recursive descent** with **fail-fast error handling** (return `Result`, stop at the first error — in the TS parser a lexer error is parked rather than returned by the token pump, every later token reading `Eof`, and raised at the parse's end or at the next speculation that judges its result). Each parser owns a lexer and maintains a single-entry peek cache over the lexer's own token POD (`peek: Option<Token>`; the TS parser's `PeekSlot` also holds a lexer error the peek hit) to avoid re-lexing during lookahead. Disambiguation is by **byte-scan lookahead** over the source, never by backtracking — except in the TS parser, where a parse may run from a `Parser::checkpoint` and be rewound when what it read turns out not to be there. A parenthesized, generic or async arrow head whose return-type `:` may be an enclosing conditional's (`a ? (b) : c => d`) is rewound when no second `:` follows it (`parse_arrow_or_rewind`, tsc's `allowReturnTypeInArrowFunction`). Even that head is speculated on only where tsc is unsure of it: a head tsc reads as a signature outright (`()`, `(...a)`, `(a: T)`, …) is parsed committed, with the rule lifted for its body. And a type-argument list in an expression is tried past its first separator, the part its lookahead matches without grading: where the tokens there spell no list, the `<` is the comparison operator (`fn(a < b, c + d > (e))`, `{ p: a < b, q: c > (d) }` — `parse_type_arguments_or_rewind`). The checkpoint (`Checkpoint`) carries the lexer cursor, the one-token window (its decoded values, line-terminator flags, and a lexer error the peek holds back), the previous token's end, the grouping depth, the depth budget and spine count, the abandoned type-argument record (its regions and error), the bare-head hint, and every scratch stack's top (the comment ledger's among them); context flags are restored by their own combinators, a few facts about the source deliberately survive a rewind (listed on `Checkpoint`), and the abandoned parse's store rows are left orphaned. (Fail-fast is the design for TypeScript and Svelte; only CSS, whose recovery is specified, is an open case — see [Open Concerns](#open-concerns).)

### TypeScript (`tsv_ts/src/parser/`)

The TS parser is the most complex, using **Pratt parsing** for expressions with multi-phase infix handling. The main modules (`mod.rs` declares the full set):

```
expression.rs            — Pratt parser core (binding powers, prefix/infix/postfix dispatch, primary + paren)
expression_arrow.rs      — Arrow function predicates and builders
expression_assignable.rs — Cover-grammar conversion of an expression to an assignable pattern
expression_braced_operand.rs — The raw scans' operand questions (whether a `}`, `>` or `)` ahead of a `/` ends an operand)
expression_literals.rs   — Object and array literal parsing
expression_lookahead.rs  — Arrow/generic/type-assertion disambiguation (byte-scan)
expression_template.rs   — Template literal parsing
expression_type_args.rs  — Type-argument byte-scan lookahead (`<Type, …>` vs `<`)
scan.rs                  — Byte-level scanning utilities (fast lookahead without lexing)
parameters.rs            — Parameter and destructuring-pattern parsing
types.rs, type_members.rs — Type-syntax parsing (annotations, type expressions; interface/type-literal members)
statement/               — Statement parsing (variable, function, class, control flow, modules, types)
```

**Pratt binding powers** (higher = tighter):

```rust
BP_COMMA: 0          // Sequence (lowest)
BP_ASSIGNMENT: 1     // =, +=, ternary
BP_YIELD: 1          // yield — same as assignment (yield takes AssignmentExpression per spec)
// ... binary operators 7-28 ...
BP_AS: 19            // as, satisfies — the relational tier (tsc's precedence)
BP_UNARY: 29         // -, !, typeof (highest)
```

The `parse_expression_bp(min_bp)` loop handles multiple phases in precedence order: binary operators, TypeScript type assertions (`as T`, `satisfies T`), assignment (right-associative), ternary, and comma.

**TypeScript ambiguity resolution** uses byte-level scanning (`scan.rs`) to disambiguate without full tokenization:

- **Arrow functions**: Scan for `identifier =>`, `(...) =>`, or `<T>(...) =>` patterns
- **Generics vs comparison**: Check for type parameter markers after `<`, scan to closing `>`
- **Type assertions**: `<T>expr` vs `a < b` — lookahead for type-like content between angles

Parser state flags manage context sensitivity: `allow_in` (disables `in` operator in for-loop headers), `top_level_as_is_assertion` (Svelte `#each` binding context, where a top-level `as` is the block's separator rather than TypeScript's operator), `grouping_depth` (parenthesis nesting), `in_ambient_context` (`declare` blocks), `in_await` / `in_yield` (the `[Await]` / `[Yield]` grammar parameters, seeded from the goal and swapped at every function-like scope), and `strict` (seeded `Module ⟹ strict`, turned on — never off — by a `"use strict"` directive prologue or a class, and gating the strict-mode rules the parser enforces (the `with` statement, the leading-zero literals, the legacy string escapes) at the point a token becomes a node; see [CLAUDE.md §Strictness](../CLAUDE.md#strictness-module-strict-script-by-directive)). Every flag but `grouping_depth` (which the checkpoint carries, and `Parser::rewind` resets) is saved and restored by its own combinator, never assigned bare, which is what lets `Parser::checkpoint` carry none of the others.

### CSS (`tsv_css/src/parser/`)

Simpler recursive descent — no operator precedence needed. The main modules:

```
mod.rs           — CssParser struct, top-level stylesheet loop
atrules/         — @media, @keyframes, @supports, etc.
selectors.rs     — Selector parsing
declarations.rs  — Rule bodies and property declarations
decl_scan.rs     — Byte scans over a declaration (declaration vs nested rule, the value's extent)
attributes.rs    — Attribute selectors
pseudo.rs        — Pseudo-class/pseudo-element selectors
value/           — Property value parsing (colors, dimensions, functions)
```

Disambiguates declarations vs nested rules with a byte scan (`decl_scan::identifier_child_is_rule`) that declines to `peek_past_boundary_whitespace()` — a temporary lexer, so no token is consumed.

### Svelte (`tsv_svelte/src/parser/`)

Template parser that **delegates** to tsv_ts and tsv_css for embedded content. The main modules:

```
mod.rs             — Public entry points
parser_impl.rs     — SvelteParser struct, root parsing (script, style, markup ordering)
fragment.rs        — Fragment and text parsing
element.rs         — Element parsing
attribute.rs       — Attribute and directive parsing
block.rs           — Control flow blocks ({#if}, {#each}, {#await}, {#key})
tag.rs             — Template tags ({@html}, {@const}, {@debug}, {@render}, {const}/{let})
expression_tag.rs  — {expr} → tsv_ts::__private::parse_expression()
script.rs          — <script> → tsv_ts::__private::parse_embedded()
style.rs           — <style> → tsv_css::__private::parse_embedded()
```

Script/style tag content is extracted by **raw byte scanning** for closing delimiters (`</script>`, `</style>`) — no tokenization inside tags.

### Multi-Language Embedding

Every embedded region shares the Svelte document's allocations — the TypeScript islands its one set of `AstStores`, the markup its own stores (`SvelteOwn`), the top-level `<style>` the document's `CssStores` (the three are the halves of the document's `SvelteStores`); each embedded region gets a fresh parser instance. There is no shared symbol table — all names are span-identity, recovered from source.

Embedded parsers track `base_offset` so spans are absolute positions in the root source, not relative to tag content. Standalone parsing passes `base_offset = 0`.

Each language also has its own lexer — no mode switching, so the hot loops carry no per-character dispatch on language context. The cost is some structural duplication between the lexers, paid in source code rather than at runtime.

### Error Handling

All parsers are fail-fast. Error context is computed **once, on the error path** — the parser stores only the byte position, and each public parse entry point fills the context over the whole document in its language's coordinates (each crate's `WIRE_COORDINATES`, the same statement its wire writer's tables read):

```rust
parser.parse().map_err(|e| e.with_context(source, WIRE_COORDINATES))
```

The context holds two things. The error's **point** (`Error::to_report`'s `start`) is where it sits in the wire's coordinates — the `start` a wire node there would carry and the `loc` the document's line rule gives it ([§`loc` lines](#loc-lines-one-rule-per-document)) — and the message's `line:col` header prints it. The **excerpt** under the message is a display line, bounded by every ECMAScript terminator whatever the language and never echoing a leading BOM, with a caret padded by display width. A format entry point parses the CR-folded text, so its error is mapped back onto the caller's bytes (`FoldedSource::parse_with`): its point is in the caller's own coordinates, the one a parse at the same goal reports for the same error. The npm packages return it as the `{kind: 'parse', message, frame, start, end, loc}` error of an `{ok: false}` result — the one-line message and the header-excerpt-caret frame apart (`Error::to_report`), the point as a span whose `end` is its `start` ([docs/cli.md §Parse errors](./cli.md#parse-errors)).

## Printer Architecture

Each language has a `printer/` module. Structure varies by language complexity; the lists below name the main modules, and each `mod.rs` declares the full set:

**TypeScript** (`tsv_ts/src/printer/`):

```
mod.rs        # Printer struct, constructors, hot source/comment accessors
program.rs    # Program-level printing orchestration (statements, blank lines, comments)
decorators.rs # Decorator printing (class-level and class-member)
expressions/  # Expression formatting (literals, functions, patterns, blocks, objects, arrays, operators, assignment, conditionals, template literals)
statements/   # Statement formatting (classes, functions, modules, type declarations, variables; control_flow/ splits if/else, loops, switch, try/jump)
types/        # Type annotation formatting (composites, signatures, members, type params, unions)
calls/        # Call and `new` expression layout (argument wrapping, call-site comments, chained call args)
chain/        # Member expression chains (analysis, doc construction, rendering)
```

Cross-cutting concerns live in flat modules alongside these: parenthesis
requirements (`needs_parens.rs`), the bracketed list body (`layout.rs`), comment
printing helpers and comment-presence queries (`comment_queries.rs`), source scans
(`source.rs`), and shared analysis utilities.

**CSS** (`tsv_css/src/printer/`):

```
mod.rs                  # Printer struct, entry points
rules.rs                # Style rule formatting
selectors.rs            # Selector formatting
declarations.rs         # Property/value formatting
values.rs               # Value formatting
atrules.rs              # @-rule formatting
value_normalization/    # Semantic value normalization (numbers, colors, whitespace)
```

**Svelte** (`tsv_svelte/src/printer/`):

```
mod.rs                        # Printer struct, shared comment/section vocabulary
root.rs                       # Format entry points, root driver, root-fragment printing
root_comments.rs              # Format-ignore directives, section freeze, hoisted-comment printing
head.rs                       # Braced-head content and layout
attributes.rs                 # Attribute formatting
text.rs                       # Text node handling
script_style.rs               # <script>/<style> formatting
frozen_body.rs                # The verbatim body of a frozen-language <script>/<style>/<template>
lifted_runs.rs                # A hoisted section written between template nodes: the source rewrite before layout
helpers.rs                    # Shared utilities
nodes/                        # Element and fragment printing
  element_doc.rs              #   Doc construction for HTML/component elements (build half)
  element_analysis.rs         #   Element analysis and layout classification (analyze/classify half)
  element_ws_sensitive_doc.rs #   Whitespace-sensitive content (<pre>/<textarea> subtrees, head <title>)
  fragment_doc.rs             #   Doc construction for fragment content (sibling walk, node dispatch)
  fragment_text_doc.rs        #   Text-child handling and word fill
  fragment_glue_doc.rs        #   Byte-glue predicates and glued-run construction
  fragment_boxless.rs         #   Nested <script>/<style> glue analysis (renders no box)
  blocks_doc.rs               #   Doc construction for control flow blocks ({#if}, {#each}, etc.)
  tags_doc.rs                 #   Doc construction for template tags (@html, @const, {const}/{let}, @debug, @render)
  special_doc.rs              #   Doc construction for svelte:* special elements
  helpers.rs                  #   Node-specific helpers
classification/               # HTML element classification (delegates to the crate's `html` module)
  element.rs                  #   Element type classification
```

### Hanging-Indent Layout (TypeScript)

The "break after an operator/keyword, then hang-indent the continuation" family
(`=`, `:`, `=>`, `as`, `satisfies`, `extends`, type-parameter `=`, and the Svelte
`{const …}` tag's `=`) is centralized in `tsv_lang::doc::after_operator`, which
exposes the two distinct shapes Prettier uses — and they are **not** interchangeable:

- **`hang_after_operator`** — `group(indent([line, x]))`. The continuation `x` is
  inside the group, so a forced break inside `x` propagates and forces the break
  after the operator. Mirrors Prettier's `break-after-operator` (`printAssignment`)
  and `printUnionType` + `shouldIndentUnionType`.
- **`fluid_after_operator`** — `group(indent(line), {id})` + `lineSuffixBoundary` +
  `indentIfBreak(value, {id})`. The value sits outside the marker group, so an
  object-like type hugs `= {` / `extends {` and expands internally instead of
  dropping to the next line. Mirrors Prettier's `fluid` (`printAssignment`,
  `printTypeParameter`).

Intersection types use a related-but-distinct idiom (`group(indent(x))` with no
leading `line` — the first member stays on the operator line, continuations indent
with a trailing `&`), kept separate in `union_intersection/` /
`type_annotation.rs`. The continuation indent is owned by the caller — the
type-alias, annotation, and function-return callers wrap the result in `indent` —
except the generic `build_type_doc` path, where `build_intersection_type_doc`
self-owns it under `wrap_in_group` so nested positions (type arguments, tuple
elements, mapped-type values) indent their continuations correctly.

### Language Differences

| Feature          | TypeScript                     | CSS                     | Svelte                |
| ---------------- | ------------------------------ | ----------------------- | --------------------- |
| String Interning | No (span-identity names)       | No                      | No (span-identity)    |
| Escape Handling  | Dedicated module (7 formats)   | Dedicated module (hex)  | Delegates to TS/CSS   |
| Public API       | Core + broad embedding surface | Core + `parse_embedded` | Orchestrates TS + CSS |

### Line terminators: `parse` takes the author's bytes, `format` folds first

`parse` never rewrites its input — its offsets are a drop-in contract with acorn /
Svelte / `parseCss` over the bytes on disk. Every **parse-then-format** entry point
instead folds `<CR>` and `<CR><LF>` to `<LF>` *before* parsing
(`tsv_lang::printing::normalize_carriage_returns`, called from each language crate's
`format` and `Formatter` (the CLI's path), each binding's format export, and
`tsv_svelte_compile`'s `canonicalize_js`, each then parsing the folded document through
its language's `parse_folded`, the last as JS), so tsv's
output is LF-only, even inside the regions it copies verbatim — a frozen embedded body, a
`format-ignore` region, a multi-line comment, a template literal. The fold returns a `FoldedSource`: the folded text plus
the line verdict its one pass took (is every terminator left a `\n`?), which each
crate's `format_folded_in` hands the printer's line table — so a folding document pays
one whole-source pass, not the fold's and then the printer's.

Ahead of the parse is the only place the question can be answered once. The printers ask
*where are the lines?* in several places that split on `'\n'` alone — `Comment::multiline`
at parse, `is_indentable_block_comment` at doc-build, and the
per-line emitters under them — and a fold applied to the finished string leaves all of them
disagreeing with the output, so the same document formats two ways on two passes. It is also where prettier folds (`normalizeEndOfLine`, in
`normalizeInputAndOptions`), and where the languages themselves do: HTML preprocesses its
input stream so that "there are never any U+000D CR characters in the input to the
tokenization stage", CSS Syntax §3.3 filters `<CR>` / `<FF>` / `<CR><LF>` to one `<LF>`,
and ECMAScript normalizes `<CR>` and `<CR><LF>` to `<LF>` in both TV and TRV. `<LS>` /
`<PS>` are deliberately untouched — ECMAScript keeps each as itself, and HTML and CSS read
them as ordinary characters.

**The one position the fold would change meaning is refused, not folded.** Svelte's
template reader ends an in-tag `//` comment (`<div // c⏎class="x">`) at `\n` alone — none of
the preprocessing above reaches inside a tag's comment — so a lone `<CR>` there is comment
text, and folding it would end the comment early and print the rest of its line as markup
(a real attribute, or a document whose own bytes do not parse). So when the fold rewrote a
lone `<CR>` in a Svelte document, the format parses the author's bytes first
(`tsv_svelte::__private::parse_folded`, the parse every Svelte format entry point runs): their parse
error is the format's error, and an in-tag `//` comment holding a lone `<CR>` with comment
text after it is refused with an `Error::refusal` whose message names the `<CR>` and
whose span (`Error::to_report`) is the `<CR>` — no syntax error, since the source is valid
Svelte: the CLI prints it after `Error:` and the npm facade returns it as `kind: 'refused'`. A
`<CR><LF>` is one line break in both readings and never refuses; a document the fold rewrote no
lone `<CR>` in pays nothing.

**A leading byte-order mark is never rewritten either — but its *position* is read the way
each oracle reads it.** Every lexer skips a U+FEFF at byte 0 and keeps its spans file-true;
what moves is the emitted offset, per `tsv_lang::LeadingBom`, which every map constructor
takes by name. Svelte's `parse` and `parseCss` call `remove_bom` before parsing, so their
offsets index the BOM-less string — the Svelte and CSS writers build their `ByteToCharMap`
`Elided`, resolving the BOM's three bytes to position 0 and every later byte one UTF-16 unit
lower (a line-1 column one lower too; the acorn islands follow, since Svelte hands acorn the
stripped string). acorn treats the BOM as whitespace, so the TypeScript writer builds
`Counted`: `Program.start` stays 0 and the first token sits at offset 1, column 1. The
JS reconstruction helper (`crates/tsv_wasm/npm/locations.js`) strips the BOM
ahead of its Svelte and CSS line tables for the same reason, and keeps it for TypeScript.
Each language's `*/whitespace/bom_prettier_divergence` fixture pins the split, in its
`expected_prettier_variant_bom.json` ([conformance_prettier.md §Whitespace: BOM
handling](./conformance_prettier.md#whitespace-bom-handling)).

### `loc` lines: one rule per document

The fold above is about the bytes tsv *writes*. The counting question is separate, and tsv
answers it once, with one definition every writer implements: every JSON object on the
`loc`-bearing wire that carries numeric `start` / `end` — in all three languages, objects
without a `type` included (`StyleSheet.content`, `<svelte:options>`, attached and root
comments) — gets `loc: {start: {line, column}, end: {line, column}}` immediately after
`end` (acorn's key order): the line (1-based) and column (0-based, UTF-16 code units) of that
object's own emitted `start` / `end`. A widened `end` (a typed block binding's, which Svelte
patches to its annotation's) gives a widened `loc.end`.

The line rule is the **document's**:

| document | line terminators |
| --- | --- |
| TypeScript (`.ts`, `.svelte.ts`) | ECMAScript's — `\n`, `\r`, `\r\n` (one), `<LS>`, `<PS>` — acorn's rule |
| Svelte, everything embedded in it included (`<script>`, template expressions, `<style>`) | `\n` alone — Svelte's `locate-character` |
| CSS | `\n` alone (`parseCss` emits no `loc`; this is what a CSS consumer gets from Svelte's locator) |

So the same script reports different lines as a `.ts` file and inside a `<script>` when it
holds a lone `<CR>` / `<LS>` / `<PS>` — each document follows its host's rule — and agrees
everywhere else, CRLF included (one ECMAScript break holding one LF). The BOM reading is
`LeadingBom`'s, above, so a Svelte or CSS line-1 column sits one lower than a TypeScript one.
`name_loc`, and the `character` field on the positions Svelte's own reader builds, are exact
functions of the span on the same table.

That is a **superset** of Svelte's wire, which carries `loc` on acorn-parsed nodes only, and
it reproduces none of Svelte's `loc` quirks: the newline its `_ as ` swallows
before a binding's colon, acorn's ECMAScript line count on the nodes it parses, the
`<script>` `Program.loc` stamped at the tag, the typed destructure's `loc.end` left at its
bracket, and an `{#each}` expression's `loc.end` left past its `as`. Each is a cataloged difference from Svelte
([conformance_svelte.md](./conformance_svelte.md)), graded at corpus scale as a named
tolerance.

The writers take the line table as `Option<&LocationTracker>` inside
`tsv_lang::WirePositions`, built at **write** time, once per document and only when `loc` is
requested — the span-only wire builds the byte→UTF-16 map alone, and no parse path builds a
line table at all. The table exists only under `tsv_lang`'s `_locations` cargo feature, which
no binding enables, so in the bindings every `loc` emitter is dead code the optimizer
removes ([Cargo feature surface](#cargo-feature-surface)). The fixtures pin the
span-only wire; the definition itself is graded by
`tests/loc_definition.rs`, an independent reference over every fixture input plus the
terminator, BOM and astral inputs no fixture can hold. The shipped JS reconstruction
(`crates/tsv_wasm/npm/locations.js`) implements the same definition over the span-only wire,
and `npm run check:loc` holds the two equal over every fixture input.

**The comment `value` is measured on the document too.** acorn's `onComment` dedents a
multi-line block comment by the `[ \t]` run opening the comment's line, and Svelte reads that
run *in the string its reader handed acorn* — which two readers manufacture (`read_script`'s
blanked prefix, and `read_type_annotation`'s `_ as `, which can swallow the newline before a
binding's colon). tsv keeps the dedent but reads the run on the document's
own line (`Comment::wire_value` → `tsv_lang::printing::strip_comment_indentation`), so the
parse records nothing about how Svelte prepared each island and both comment emitters — the
root `comments` array and the attached `leadingComments` / `trailingComments` copies — answer
from the comment and the source alone. The two differ only on the line where a manufacture
ends, a cataloged divergence ([conformance_svelte.md §Comment Attachment
Differences](./conformance_svelte.md#comment-attachment-differences)); which line is read is
pinned by `tests/comment_dedent_document_line.rs`, and the line-terminator classes the dedent's
two steps read by `tests/comment_dedent_line_terminators.rs`.

### Source-Based Printing

All printers accept `source: &str` to preserve escape sequences:

```rust
// Extract raw from source (preserves escapes)
let raw = &source[span.start as usize..span.end as usize];

// vs. Format from decoded AST
write!("{}", value);
```

**When to extract raw:**

- String literals (preserve unicode escapes)
- CSS selectors/property names (preserve CSS escapes)
- Comments (preserve exact formatting)

**When to format from AST:**

- Numeric literals
- Keywords and operators
- Element tag names

**What the AST stores instead of raw text.** Verbatim source text is *not* cached
on nodes — it is recovered via `span.text(source)` on demand (string, template,
regex, selector, and comment text all read from spans; `Text` keeps a `raw_span`
with a lazily-derived `Text::data()` that borrows the slice unless HTML entities are
present). Two kinds of owned data remain on nodes, both deliberate:

- **Genuinely decoded text** — `StringCooked::Decoded`, `TemplateCooked::Decoded`
  (escape sequences resolved). Both the `tsv_ts` and `tsv_css` string literals hold a
  `StringCooked` whose common `Verbatim` arm is span-recovered and allocation-free; only
  the `Decoded` arm — which a span can't reconstruct — holds text of its own, copied once
  at parse into the stores' text pool: a `PoolText<Text>` in `tsv_ts`, a `PoolText<CssText>` in
  `tsv_css`.
  Don't "restore" a `Decoded` value to span extraction — verify a field is a *verbatim*
  source slice before assuming it's a redundant copy.
- **Precomputed derived scalars** — a node caches a small derived value (a `bool`/
  `u16`), never the raw text, so hot predicate readers stay source-free without
  re-scanning: `TemplateElement.has_newline` and `RegexLiteral.pattern_width` (the
  `tsv_ts` printer's `is_simple_call_argument` checks), `Comment.multiline`.

A handful of verbatim CSS leaves whose *enclosing* span is larger than the leaf (an
at-rule name after `@`, a declaration property, an `@import` `supports()` name) are
still stored as text of their own — a `PoolText` in the stylesheet's text pool —
rather than a dedicated leaf span — a benign, low-frequency exception, not a stored
raw cache of the printed text. The CSS **function** name inside `name(args)` is
instead a span (`CssValue::Function::name_span`), because the copy was the smaller
half of the cost: a printer that must *prove* a stored text is the head of its span
pays a guard on every ask — measured twice as a wash against the copy itself — where a
parser that records the span makes both disappear. A span also cannot carry a decoded
text, which forbids a bug the stored text hid: two producers stored a *decoded* name into a
field documented verbatim, so an escape-spelled `@import \6c ayer(` printed `layer(`. **When a leaf on this list
looks like a redundant copy, price the guard its absence would cost the printer, and
check every producer stores the verbatim bytes.**

## Comment Handling

Comments are stored **separately from AST nodes** in a flat comment array at each root level (`Program.comments` and a Svelte `Root.comments` — each a `Run<Comment>`, a run of the TypeScript stores' comment rows read through `AstView::comments`; `CssStyleSheet.comments` — a `Vec<Comment>`). This is the "detached model" used by prettier.

TypeScript and Svelte comments ride the stores. A Svelte `Root.comments` lives in the document's TypeScript half beside its scripts' runs: when one top-level script alone holds comments it IS that script's `Program.comments` run, no copy; otherwise the parser merges the already-ordered inputs — the two scripts' runs and the template's comments, gathered on a scratch stack of the own half (`SvelteOwn::comment_scratch`, one frame for the whole parse, rewound with the embedded-parse ledgers when a region is parsed twice) — through `tsv_ts::__private`'s write surface into a run of their own (a release build sorts the template's comments only if they arrive out of order). The run is for uniformity, not speed — the list's cost is below what a measurement resolves. CSS keeps its stylesheet's `Vec<Comment>` deliberately: its cost is likewise below measurement, and as a run it would be one more scratch stack that every sub-parse recovery arm (`truncate_scratch`, `tsv_css/CLAUDE.md`) must rewind — a hazard bought for nothing.

### Core Type

```rust
pub struct Comment {
    pub content_span: Span,          // content WITHOUT delimiters; text via content(source)
    pub is_block: bool,              // true for /* */ or <!-- -->, false for //
    pub multiline: bool,             // content contains '\n' (precomputed; block-only in practice)
    pub span: Span,                  // full comment span, delimiters included
    pub from_template_reader: bool,  // collected by Svelte's template reader (in-tag), not acorn
    pub owned_by_node: bool,         // bound to the token after it; printed by that node,
                                     // not the enclosing gap (see docs/comments.md)
}
```

Comment content is **not stored owned**. The text is a pure delimiter-stripped
sub-slice of source (no decoding for JS/TS/CSS comments), so `Comment` keeps a
`content_span` and the text is recovered on demand via `Comment::content(source) ->
&str` (slicing the host document the spans were recorded against). This drops a
`String` allocation per comment in the lexer plus the parser's collect-clone, and
makes every field `Copy`. `multiline` is precomputed so the multi-line-block
expansion checks stay O(1) and never need `source`. A `#!` hashbang is a line
comment whose content includes the `#!` (no delimiter stripping); the lexer records
each comment's content start so derivation never has to re-guess delimiter widths.

### Lookup Functions

The `tsv_lang::comment` module provides O(log n) lookup, funnelled through the single
physical entry point `find_first_comment_from` (a verified one-entry hint over a
`partition_point` — see [comments.md](./comments.md)). **Every
range lookup names the axis it answers on** — there is deliberately no axis-less
`comments_in_range`, because the three questions differ in whether an *owned*
comment counts, and a caller that doesn't say which it means is the bug. The axis
table (which caller asks which) is in [comments.md](./comments.md); the functions are:

| axis | walk | after a comment | existence |
| --- | --- | --- | --- |
| **to emit** — "which must *I* print here?" (owned skipped) | `comments_to_emit_from()` | — | `has_comments_to_emit_from()`, `has_line_spanning_comments_to_emit_from()` |
| **on page** — "does any comment occupy the page here?" (owned counted) | `comments_on_page_from()` | — | `has_comments_on_page_from()`, `has_multiline_block_comments_on_page_from()` |
| **in source** — "what bytes are physically here?" (owned counted) | `comments_in_source_from()` | `comments_in_source_after_comment()`: the comment's successors, by index, never through the hint | — |

Each walk and existence check is keyed on the range's first index, which the caller has already found; `comments_to_emit_in_range()` and `has_line_spanning_comments_to_emit_in_range()` also take a range and search first, for a caller with no printer and so no window (`tsv_ts`'s chain analysis asks the second). Each printer reaches them through `*_between()` wrappers that read its comment-free window ahead of the search: the TS printer wraps them all (`Printer::comments_to_emit_between()` and siblings), the Svelte printer the three walks and the to-emit and on-page existence checks, and the CSS printer the to-emit walk and existence check.

Plus the axis-independent primitives:

- `classify_comment()` — Determine if trailing, leading-own-line, or inline
- `ClassifiedComments::from_index()` — Batch classify all categories in one pass, from the index the caller's window-reading lookup found
- `find_first_comment_from()` — Binary-search index of first comment with `span.start >= pos`
- `CommentFreeWindow` — the comment-free window a printer keeps over its array: every search refreshes it (`search_from()`), each printer's inline `first_index_between` gate reads it (`contains()`) ahead of one outlined search, `next_comment_start()` answers an unbounded walk, and `take_from()` hands it between printers over the same array (a Svelte printer and the island TS printers it constructs)

### Printer Strategy

Printers find comments via range-based lookup between nodes — on the **to-emit**
axis when the question is "what do I print", which is the common case for a gap
between two siblings:

```rust
// Between two sibling nodes
// The printer's wrapper over `comments_to_emit_from` — it reads the
// comment-free window ahead of the search.
let comments = self.comments_to_emit_between(prev_end, node_start);

// Classify each comment
for comment in comments {
    match classify_comment(comment, prev_end, node_start, source) {
        Trailing => { /* attach to previous */ }
        LeadingOwnLine => { /* own line before next */ }
        LeadingInline => { /* same line as next */ }
    }
}
```

A layout gate over the same range asks the **on-page** axis instead (`Printer::has_comments_on_page_between`) —
an emit-keyed gate is blind to every owned comment it guards
([comments.md](./comments.md) names this as a standing corollary).

### Tradeoffs

- **Pro**: Simple AST, no duplication, memory efficient, matches prettier's model
- **Con**: Printers must manually track `prev_end` positions; edge cases require careful span math

Higher-level comment attachment helpers were evaluated for extraction to tsv_lang and rejected: the primitives (binary search + classification) are the right abstraction, and per-printer handling is language-specific — each language attaches comments differently relative to its node types. Re-evaluate if genuine duplication emerges across tools.

### Format-Ignore Directives

A `format-ignore` / `prettier-ignore` comment suppresses formatting of the construct that follows it, or of the TypeScript statement it trails (single directive), or — in Svelte templates — a `format-ignore-start` … `format-ignore-end` pair suppresses a range. Recognition is a thin string-level layer over this detached model: `tsv_lang::is_format_ignore_directive` (and `is_format_ignore_range_start` / `_end`) match the trimmed comment text and are the single source of truth for the directive set. Recognition alone doesn't honor: in TS a directive freezes what follows it only when it is **alone on its line** (the placement floor, `directive_alone_on_line`), and a statement it trails only from that statement's own same-line run (`Printer::statement_freeze`); any other placement is an ordinary comment (see [directives.md §Placement](./directives.md#placement)). Each printer checks the gap before a node for a recognized, placement-qualified directive and emits the node's raw source span (`span.text(source)`) instead of a formatted doc. In a Svelte template the frozen span is that span less the one run that is not the construct: the parser folds a text node's own edge whitespace into it, and those runs are *separators* the printer still owns, so the trailing one is dropped wherever the boundary after it is the printer's to emit (`Printer::format_ignore_frozen_span`). The gap in FRONT of a frozen node is the author's and is printed exactly once — never doubled with a break the slice already carries, never invented where they glued the directive to the node (a break there injects a rendered space), never eaten where they wrote one (deleting it removes a rendered space). The tsv-native `format-ignore` family is canonical; the `prettier-ignore` family is honored as a compatibility alias for prettier-authored code. See [directives.md](./directives.md) and [conformance_prettier_ignore.md §Format-ignore directive](./conformance_prettier_ignore.md#format-ignore-directive).

## Allocation & Memory

Native tsv runs on the system allocator — no `#[global_allocator]`, no alternative-allocator dependency. The one exception is WebAssembly: `tsv_wasm` sets a wasm32-gated `#[global_allocator]` to [talc](https://github.com/SFBdragon/talc) (pure-Rust, `no_std`; its `WasmGrowAndExtend` source), replacing std's default dlmalloc — the WASM format path is allocation-bound enough that the allocator itself was a measured wall, and the extend source holds the long-lived instance's linear-memory high-water at dlmalloc parity. It is a wasm32-only target dependency, so what it pulls in (`lock_api` and `allocator-api2`, plus `scopeguard`) reaches the wasm32 graph alone. The performance posture is otherwise structural: each layer avoids allocation by design rather than allocating faster.

**Lexing — spans, not strings.** Tokens store `u32` byte offsets (`start`, `end`) into the source, never slices or copies — `Token` is a small POD `{kind, start, end}` (12 B, tsv_svelte's too; each size pinned by a `const` assert) that a byte cursor over the source emits — the lexer dispatches on raw bytes (`cur_byte`) and decodes a `char` only at its non-ASCII branches. The exception is deliberate: a string literal's decoded value is materialized only when it actually contains escape sequences, decoded into a **reused scratch buffer held out-of-band on the lexer** (`Lexer::decode_scratch`, borrowed via `decoded_str` and copied out at receipt — into the stores' text pool in `tsv_ts` and `tsv_css`) so no per-literal `String` allocates and the per-token `Token` stays pointer-free. Comments are spans too — the token is a bare comment kind and the `Comment` node carries a `content_span`, recovered from source on demand and never copied. On the parser's hot path (`advance`, plus the CSS and Svelte lookaheads) the lexers write the token in place into the parser's slot (`next_token_into`) rather than returning a by-value `Result<Token, Error>` through a stack slot the parser would reload and re-scatter; other TS and CSS callers take it by value (`next_token`); the Svelte lexer has no by-value form.

**Internal AST — in stores, span-identity names, no raw text.** TypeScript's expressions, statements, types and rare wide payloads are rows of per-document stores named by typed ids; a child list is a `Run` over a store (of ids, or of the elements themselves for a list built by value); TypeScript's decoded strings and comments live in the same stores, so its whole tree is there; every CSS list but the stylesheet's top-level comments (a `Vec<Comment>`, deliberately — [Comment Handling](#comment-handling)) is a value run over a store of its element type and every CSS string pool text, in a stylesheet's stores; every Svelte template list is a value run in a document's own stores, the one string it keeps as text of its own is pool text there, and its `Root.comments` is a run of its TypeScript half; in all three, small children are kept inline by value (see [Nested AST](#nested-ast-in-stores-inline-by-value-recursive-edges-by-id) for the layout rationale). Identifier names are span-identity — an `IdentName` records the raw name-token length and the name is re-sliced from source; only the rare `\u`-escaped (or oversized) name carries its decoded form, as pool text behind an escaped-name row. Svelte element/attribute names are span-identity too (`source[name_span]`; a padded `{ shorthand }`'s span is the identifier alone), so there is no shared symbol table anywhere. Raw source text is never duplicated into the AST — printers re-slice via `span.text(source)`; the few deliberate stored-raw caches are cataloged in [Source-Based Printing](#source-based-printing). What remains as owned data is genuinely decoded: string-literal values (only when escaped) and the like, copied once into the text pool.

**Residency — parked capacity is kept, never trimmed, and capped only for the free functions.** A parked store set (a language crate's per-thread slot, or the one a `Formatter` owns) keeps the capacity its largest document grew: a reset rewinds every store, scratch stack and text pool in place and trims nothing, which is what lets a warm loop parse without allocating. The memory is released by dropping the `Formatter`, by retiring the thread a binding parked its stores on, or, for a WASM instance, by `reinstantiate()`. The public free functions share the bindings' per-thread slots (the stores, and `tsv_lang`'s doc-arena slot, `doc::arena::with_one_shot_doc_arena`) under one bound: each slot is parked back only while its capacity is at most `tsv_lang::store::ONE_SHOT_PARK_CAP_BYTES` (1 MiB) and dropped otherwise, so a library caller's thread retains at most about 4 MiB (the TypeScript, CSS and Svelte-template stores and the doc arena), released at thread exit; a caller that wants the capacity under its own ownership holds a `Formatter`. One further slot is capped the same way on every path, the bindings' included: `tsv_ts`'s comment-attach scratch (`ATTACH_SCRATCH`, `ast/convert/comments.rs`). The bindings' own park of the stores and the arena stays uncapped, as does each binding's parked tape sink and the native loader's reused tape buffer on the JS side (grown by powers of two to the largest tape and kept, up to a fixed cap) — per binding in [tsv_ffi §Architecture Position](../crates/tsv_ffi/CLAUDE.md#architecture-position), [tsv_napi §Threading & host residency](../crates/tsv_napi/CLAUDE.md#threading--host-residency), and [tsv_wasm §Memory Residency](../crates/tsv_wasm/CLAUDE.md#memory-residency).

**Svelte template nodes — contiguous storage.** Fragment children are a `Run<FragmentNode>` of enum values rather than boxed nodes, keeping siblings contiguous in their store for the printer's traversal loops.

**Doc building — the doc arena.** All doc nodes live in a contiguous `DocArena` (two flat `Vec`s: nodes and child lists, plus the text pool and a boxed direct-mapped static cache), referenced by `u32` `DocId`s — no per-node heap allocation, no drop glue (`DocNode` is trivially droppable, `const`-asserted). Static text is **interned per document**: repeated `text(",")` calls return one shared `DocId` instead of allocating per call — sound because statics are position-free at render, nodes are append-only, and no consumer keys on an interned node's identity (the identity-keyed tables — the keyed-group map, the swallow/comment side-sets — key only on nodes that are never interned).

The hottest statics (the punctuation that is three quarters of a run's `text()` calls) and the stateless singleton nodes — `empty()`, the four `Line` kinds, `LineSuffixBoundary`, `BreakParent`, `FlushBreak`, the flow-probe sentinel — form a **prelude** seeded at fixed ids ahead of every document (by the constructors and `reset()`), so a literal `text(",")` or a `line()` folds to a constant with no lookup. A delimiter or operator a builder *receives* is therefore passed as a `DocId` built at the caller: a `&'static str` parameter reaches `text()` as a runtime value and pays the prelude's switch at every call. A `Line` node carries no mode or indent (the enclosing render command supplies both per visit) — the layout analog of "statics are position-free" — so every `line()` in a document is one node. Every other static goes through the static cache, mapping a `&'static str`'s address to its precomputed visual width and the current document's node for it.

The single-shot `format()` path takes the thread's parked arena (`tsv_lang::doc::arena::with_one_shot_doc_arena`), or pre-sizes a fresh one from source length when the slot is empty (~2 nodes per source byte, text pool at source/8; `DocArena::with_source_size_hint`), and parks it back only while its capacity is at most 1 MiB (residency, above). Multi-file drivers (each language crate's public `Formatter`, which the CLI's dir-walk workers hold, and the FFI/NAPI/WASM bindings, which share the free functions' one per-thread slot, `doc::arena::with_doc_arena`) reuse one arena across calls uncapped via `DocArena::reset()` — the doc-IR analogue of the parse stores' reuse — clearing the node/child/text-pool/memo stores while retaining capacity (the static cache's width halves deliberately survive, keyed on `'static` string addresses; its interned node halves are invalidated in O(1) by the reset's generation bump). The printers borrow `&DocArena` so the caller owns the reusable one (`__private::format_ast_in` is the borrowed-arena entry point).

The builders' transient parts-lists are pooled the same way: wide-list builders (statement / object / array / parameter / specifier lists) draw a `DocBuf` from a recursion-safe arena free-list (`pooled_docbuf()`) instead of a fresh `SmallVec` per call, collapsing a document's many list-assembly spills into a handful of long-lived reused buffers (byte-identical; allocation only). Parts produced one at a time go through `DocArena::concat_iter`, which pulls three before opening any buffer — most assemblies hold one or two parts, and a one-part concat is its part — so the common case builds no buffer (byte-identical too: parts are pulled in the order a `collect` would build them).

Embedded languages build doc nodes into the host file's arena rather than nesting their own. Identifier text never enters the doc tree: names emit as `DocText::SourceSpan` spans resolved at print time (see [DocText](#doctext-static-pooled-sourcespan-verbatimspan)); verbatim source text (comments, template chunks, Svelte markup text) is `SourceSpan` too, while a format-ignored JS-level frozen slice emits as the layout-opaque `VerbatimSpan` (a frozen Svelte template node stays `SourceSpan`: prettier-plugin-svelte joins its lines with `literalline`, a break every enclosing group sees) — and built text a printer actually constructs is copied once into the arena text pool (`Pooled`, assembled piecewise via `DocArena::pool_writer()` when no ready-made slice exists), so nodes themselves never own strings.

**Rendering — pre-sized output, stack-allocated scratch.** The per-render output `String` is reserved from arena node count (`DocArena::estimated_output_capacity`, clamped against pathological initial sizes), and the hot per-piece render-and-write seams (the TS/CSS printers' `write_arena_doc`, the Svelte printer's `render_doc_immediate` and `<script>`/`<style>` block renders) render through the `*_into` entry points into an arena-parked scratch buffer (`DocArena::take_render_scratch` / `park_render_scratch` — the render analog of `pool_writer()`'s parked scratch: one warm buffer per file instead of an alloc/free per rendered piece, with a fresh-fallback empty default so nested renders stay correct). `OutputBuffer` pre-allocates from source length for the Svelte printer's direct writes.

The CSS printer skips the render altogether for a piece that fits the rest of its line: `arena_try_print_flat_into` writes the doc's texts straight onto the printer's buffer in one width-charging walk and refuses anything it cannot prove the renderer prints identically, so only a piece that wraps takes the scratch path (the argument is the module doc of `tsv_lang`'s `doc/arena_render_flat.rs`).

The `fits()` lookahead runs on an inline `SmallVec` stack, and the render loop's pending line-suffix buffer stays inline for the common small sub-render (the renderers run once per CSS declaration/value and per Svelte template expression, so each would otherwise allocate from empty); the render command stack is a parked `Vec` instead — each top-level render borrows it with the pooled line-suffix buffer (`borrow_top_render_stack` / `borrow_line_suffix_scratch`), and each nested sub-render takes its own parked stack (`take_sub_render_stack`), so every render starts from warm capacity rather than growing a `Vec` from nothing — the render's keyed-group map is an arena-parked `Vec` of `(DocId, broke)` entries (`DocArena::keyed_group_modes` — one entry per keyed group INSTANCE, keyed on the group's own node, which a `GroupId` names, as prettier's id is a per-group `Symbol`; appended in resolution order and searched newest-first by the reader, which sits close behind its group; no per-render `HashMap`, and its capacity warms once per arena; the top-level render clears it on entry, and every fill-item and line-suffix sub-render nested in that render shares it, as prettier's one `groupModeMap` is shared), and comment-classification buckets are `SmallVec`s sized for the common 0-2 comments case.

**Lazy work over eager caching.** Line/column positions are computed only when they are asked for: the error path walks the source once for its one point (`WireCoordinates::point`), and the opt-in loc wire behind the `locations` cargo feature builds a line table and answers by O(log n) binary search over line-start offsets (`LocationTracker`); the span-only wire every binding emits builds no line table. Error context (the point and the excerpted line) is computed only on the error path. Svelte `Text::data()` decodes entities only when entities are present, borrowing `raw` otherwise.

**Boundaries — serialize once, copy once.** `convert_ast_json_bytes` emits compact wire JSON without any intermediate `serde_json::Value` — all three languages write it directly from the internal AST via the writer (see [Closed Scope, Open Convention](#closed-scope-open-convention)) — into a buffer pre-sized from source length (`tsv_lang::estimated_json_capacity`, a per-wire bytes-per-source-byte ratio — the JSON sibling of the render-path pre-sizing above); the writer's tape copy writes the same wire as the binary tape ([tape_format.md](tape_format.md)) from its own copy of the same walk. FFI returns a leaked `Box<[u8]>` the caller frees via `tsv_free` (`tsv_free_tape` for a tape) — one serialization, one buffer; the full ownership and panic-safety contract is in [crates/tsv_ffi/CLAUDE.md](../crates/tsv_ffi/CLAUDE.md). WASM and N-API ship the AST across the boundary as the tape, which a generated decoder builds the JS object graph from, rather than building it node by node. The CLI reads each file into one `String` and drops all per-file state before the next; worker threads share only an atomic index into the file list.

The profiling tools — including when to reach for heap profiling — are in [performance.md](./performance.md); the measurement method is [performance_method.md](./performance_method.md).

## HTML Classification (tsv_html, tsv_svelte's `html`)

Two homes, split by whose answer it is. `tsv_html` (published) holds HTML spec data and the
answers the spec gives — the long-term target is a spec-faithful HTML library:

```rust
pub fn match_named_character_reference(input: &str) -> Option<NamedCharacterReference>; // the named character references table
// NamedCharacterReference::name() / characters(): the matched row's two columns
```

The answers Svelte's compiler and prettier-plugin-svelte give, which tsv's Svelte support must
reproduce exactly, are private to `tsv_svelte` (its `html` module; `tsv_svelte_compile` and
`tsv_debug` reach the few they read through `tsv_svelte::__private`):

```rust
// element classification
fn is_block_element(name: &str) -> bool;
fn is_void_element(name: &str) -> bool;
fn is_foreign_element(name: &str) -> bool;  // SVG/MathML
fn is_svg_element(name: &str) -> bool;
fn is_mathml_element(name: &str) -> bool;

// tag names: Svelte's auto-close table and the tag-name tail class
fn svelte_autoclosing_row(name: &str) -> Option<SvelteAutoclosingRow>; // then `is_closed_by(next)`
fn is_svelte_tag_name_tail_char(c: char) -> bool;

// whitespace and entities
fn preserves_whitespace(name: &str) -> bool;
fn decode_character_references(html: &str, context: ReferenceContext) -> Cow<'_, str>;
```

Inline-ness is derived by negation in consumers (`!is_block_element(...)`) — no positive inline list exists.

Pure functions over names and text, independent of any one tool, so the formatter, a linter
and the compiler share them without duplication.

## Fixture-Driven Development

Fixtures are **semantic test data** consumed by parser and formatter:

- Organized by features, not tools
- `input.svelte` is always canonical (formats to itself)
- `output_prettier.svelte` documents prettier differences
- `unformatted_*.svelte` variants test normalization
- Automatic validation enforces conventions

Scales at O(features) rather than O(tools × features).

## Key Design Decisions

- Two ASTs — Optimize internal for speed, public for compatibility
- Multi-crate — Compile isolation, independent consumption
- Closed scope, open convention — Per-language ownership; concrete types end-to-end; no central registry
- Separate lexers — Zero mode-switching overhead
- Pratt parsing — Clean operator precedence for TS expressions
- Span-identity names — no symbol table; identifier and element/attribute names are recovered from `source[span]`
- Detached comments — Simple AST, O(log n) lookup, matches prettier
- Doc builder — Prettier-style declarative formatting
- Source threading — Preserve escapes without AST duplication
- Span-only wire — `loc` is derived from the offsets and the source (`{locations: true}`), emitted only on request
- Fixtures as data — Reusable across tools, O(features) scaling

## Traversal and Extensibility

A generic `visit(node, callback)` across all three languages is not feasible — the AST types are fundamentally different (TypeScript's large expression grammar vs CSS's small node set vs Svelte's elements/text/blocks). No useful common `Node` trait exists.

tsv_svelte already does multi-language traversal in its printer: walk the Svelte AST, delegate to tsv_ts for `<script>`, delegate to tsv_css for `<style>`. A future linter would follow the same delegation pattern.

The crate structure scales to new languages and tools. A new language crate depends on `tsv_lang`, implements its own lexer/parser/AST/printer, and gets the doc builder formatting algorithm for free. A new tool (a linter, an analyzer) consumes the same internal AST and adds its own layers (visitor traits, scope resolution, diagnostics).

## Architectural Decisions

Decisions made during development with rationale preserved for future reference.

### Nested AST in Stores (Inline by Value, Recursive Edges by Id)

**Why stores:** the motive is identity, not formatter speed. A formatter needs no per-node
identity — it recovers parent and siblings from the walk — but the tool layers (the checker,
the compiler, a linter) do, and an id is a dense, stable name for a node that a reference into
an arena is not. Beside it: a parsed tree owns its storage (no lifetime threads through every
signature), and native memory falls with 4 B ids where pointers were 8. The costs are the ones
this section guards: the bounds check on every id read is permanent while `unsafe_code` is
forbidden, a stale or foreign id reads a wrong row silently, and wasm32 gains no density, its
pointers having been 4 B already. A store read is a load of the store's slice header and one
indexed load, and rows are pushed in about parse order, which approximates traversal order.
The `DocArena` (the doc-builder IR) is the same pattern for the build-once/render-once doc tree.

Every parsed tree lives in per-document stores named by typed ids: TypeScript's in
`AstStores` (its decoded strings and comments included), CSS's lists and strings in a
stylesheet's `CssStores` (all but its top-level comments, a `Vec<Comment>` on the stylesheet),
and the Svelte template's in the own half of a document's `SvelteStores`. No parse takes an
arena. Each crate's `src/ast/stores.rs` declares its stores and `src/ast/view.rs` its accessors; the
shape is the same in all three:

- **An edge to a recursive or rare node is an id** into its type's store: `ExprId`, `StmtId`,
  `TyId`, and one id type per stored payload (`ArrowFnId`, `FnDeclId`, `ImportTypeId`, …).
- **A list is a `Run`**: of ids where the elements are already rows (`Run<ExprId>` for call
  arguments, `Run<Option<ExprId>>` for array elements, `Run<StmtId>` for every statement body,
  `Run<TyId>` for every type list), or of values where the parser builds the elements whole and
  nothing else holds them (`Run<ObjectProperty>`, a CSS block's children, a Svelte fragment's
  nodes), built on the element type's scratch stack and flushed into its store as a block.
- **Text that is not the source's own bytes is pool text** (`PoolText<F>`, one family per
  language); text that is stays a span.
- **Every row is `Copy`** and is read by reference through the family's one-word view
  (`AstView`, `CssView`, `SvelteView`).
- **A pushed row is never edited or truncated**: a parser that replaces a node (a cover-grammar
  conversion, an annotated binding pattern) appends the new row and orphans the old.

TypeScript's stores are shared across a Svelte component's embedded islands. The rest of this
section states the layout rules the stores keep.

```rust
pub struct Program {
    pub body: Run<StmtId>, // the statement store's ids
    pub comments: Run<Comment>, // a run of the comment store; not the per-node target
    pub span: Span,
    // no interner / symbol table — identifier names are span-identity, recovered
    // from source[span]; the rare escaped name carries a PoolText<Text> into the text pool
}

pub struct Statement {
    pub span: Span, // hoisted out of the variants: a span read is a field load
    pub kind: StatementKind,
}

pub enum StatementKind {
    VariableDeclaration(VariableDeclaration), // small → inline by value
    IfStatement(IfStatement), // test: ExprId; consequent: StmtId
    // …
}
```

A parse returns the tree with the stores it wrote (`ParsedTs`, `ParsedCss`, `ParsedSvelte`,
whose stores hold its own half, a TypeScript half and a CSS half), or writes into a caller's
warm stores (`*_into`). Each crate parks its stores per thread between documents (`with_stores`,
which every parsing binding export runs under; `WarmStores` for a slot the caller owns, as each
`Formatter` does); a Svelte document's language halves are the boxes the `tsv_ts` and `tsv_css`
slots hand over, so a thread parks one store set per language. Each crate declares its own
`thread_local!` slot over the generic protocol in `tsv_lang::store::park`; the free functions'
1 MiB cap and the release valves are [residency](#allocation--memory). `format` / `convert`
consume a parse into an owned `String` or JSON, so nothing borrowed escapes the call (no
self-referential ownership — `unsafe_code = "forbid"`). Identifier and element/attribute names
are **span-identity** — recovered from `source[span]` at each consumer, with the rare escaped
name carried as pool text — so no name-table lifetime lands on the AST or the parser.

**A handle is checked for its type and its bounds, and for nothing else.** An id, a run or a
pool handle means something only to the stores that minted it, and only until they reset (a
park resets them). The type system refuses a handle of the wrong row type (or pool family),
and a read past the store's end fails; a same-type id kept past a reset, or minted by another document's stores,
that lands in bounds reads some other row, silently, in every ordinary build. Only the `_internal_store_check` feature (in the `_internal_audits`
umbrella; `tsv_lang::store::STORE_CHECK` says whether a build carries it) catches either, by
stamping an instance and a generation on every store, pool and handle and comparing them on
each read and each equality test. It widens every handle, so a build carrying it never
supplies a performance number. An id dies with its parse: no id minted for one document may be
read after the stores move on, warm stores (a `Formatter`'s, a thread's parked slot) included.

**A memo keys a row by its address only when the row is read in place.** Every row is `Copy`,
so a node read by value is a copy on the stack, and the next copy, of another node, can reuse
its slot: a memo keyed by that address answers the first node's question for the second,
silently. The TypeScript printer's address-keyed memos (the chain share map, the leading-edge
descent's memo) key a `NodeAddr`, minted only by `NodeAddr::of` over a reference an accessor
returned (or a field of one) and bounded by a sealed trait to the row types some memo keys, so
a `&&Expression` or an id slot is refused at compile time; what the bound cannot see, a
by-value copy, the store-range guard catches, asserting the address lies in a store row
(`AstStores::holds_address`). The Svelte printer's fragment memos (the edge index
`fragment_edges`, the glue cache, the root's `format-ignore` pairing) key a run of fragment
nodes by its slice's address the same way (`NodeSliceAddr`, `NodeSliceKey`), asserted against
`SvelteView::holds_node_address`, so a reader hands them a slice of the store, never one over a
copied node. Both guards compile in a build with debug assertions or with the language crate's
`_internal_store_check` feature (`tsv_debug`'s `_internal_audits` turns it on, so every
`--profile corpus` audit runs them), and are `#[cfg]`-removed everywhere else: a shipped
artifact carries neither, its `.text` byte-identical to one built without the guards.

**Inline-by-value layout, size-minimized only at the variants that set an enum's
width.** A node holds its children inline by value unless a child is recursive or
rare and wide.
Inline fields are
*not* indirected to shrink node size in general — the formatter is traversal-bound,
and the extra pointer-chases that size-minimization adds on hot traversal paths cost
more than the cache-density they buy.

**The deliberate exceptions are two density rules, because an enum's width is the ELEMENT
width of everything that holds one.** An `Expression` slot is paid on every row of the
expression store (a parameter list's run among them); a `Statement` slot on every row of
the statement store and every `?`-propagation copy out of the parser. So a variant wide
enough to set its enum's size on its own taxes the whole tree, while the hop to a stored
payload is paid only where that variant is actually spelled. Where such a variant is also
**rare**, it holds its payload by id, a row of a store of that payload's own type:

- `Expression` is **32 B** — `ClassExpression`, `FunctionExpression`,
  `ArrowFunctionExpression`, `MetaProperty` and `TaggedTemplateExpression` are stored.
  Together they are ~3% of expressions in real source (the two widest, ~0.02%). The
  variants next in width are common — `CallExpression` is 14–21% of expressions — so the
  rule moves down a level there: what is stored is their **rare field**, behind a 4 B id
  only the node that has one pays a hop for. A call's and a `new`'s type arguments are a
  row of their own store (`TypeArgsId`; rare on calls, a minority of `new`s), an object or
  array pattern's or a rest element's annotation and decorators a row of the same store an
  `Identifier`'s binding extras use (`BindingExtraId`; a minority of patterns, a tiny share
  of expressions), an identifier's escaped name a row holding its pool text
  (`EscapedNameId`; only a `\u`-escaped, oversized or synthesized name has one), and the
  comment-bound pair, rare as a whole, is stored whole (`CommentPairId`). A template
  literal keeps no span of its own (its quasi's sits on the tagged template that holds
  one). That leaves `Identifier`, 20 B, the widest variant, so `ExpressionKind` is 24 with
  an explicit tag. The tag is pinned explicit on purpose: at the width of its
  widest variant, rustc niches the tag into that variant's `bool`, and every `match` on
  the kind decodes it from there, several instructions where an explicit tag takes one
  load — at an unchanged size, so the size pin cannot see it. A test-build pin beside the
  enum asserts every payload at least 4 B narrower than the enum, over an exhaustive list
  of its variants, so a variant that grows to fill it fails the build.
- `TSType` is **48 B** — `TSFunctionType`, `TSConstructorType`, `TSImportType` and
  `TSInferType` are stored, which leaves the inline variants (the widest 44 B) room for an
  explicit 4 B tag, pinned as `ExpressionKind`'s is: inline, `TSFunctionType` filled the
  enum and rustc niched the tag into its first word. No field holds a `TSType` by value:
  the type parser's deep precedence ladder pushes each type to the type store at its
  builder's tail and returns the row's id
  (`Parser::parse_type`) — the second rule below, applied to a return instead of a
  field — and every holder keeps that id, the lists included (union and intersection
  members, tuple elements, type arguments and template-literal types are `Run<TyId>`, a
  4 B element on both targets, where a by-value one would be the whole node), so the
  width is paid once per type, by its row.
- `Statement`'s rare declaration heads are stored for the same reason
  (`TSTypeAliasDeclaration`, `ExportDefaultDeclaration`, `ClassDeclaration`,
  `FunctionDeclaration`, `TSInterfaceDeclaration`, `TSDeclareFunction`,
  `ExportAllDeclaration`, `TSImportEqualsDeclaration`, `TSEnumDeclaration`,
  `TSModuleDeclaration`, `TSExportAssignment`), and one level down `ForStatement`,
  `ForOfStatement` and `ForInStatement` hold their heads by id. Each of those heads is ≤0.2%
  of statements on real source and a classic `for (;;)` is 0.05–0.22%. Rarity, the second
  rule below and its one exception hold `Statement` at **32 B**.

All three widths are pinned by `const` asserts in `ast/mod.rs`, so a variant
that widens any of these enums fails the test build rather than silently fattening every
slice element and thinning the depth limits' margin. The pins are rustc's layout, not a
guarantee, so they compile under `cfg(test)` only and a toolchain that lays a type out
differently never breaks a consumer's build; the wasm32 widths are pinned in `tsv_wasm`,
which `npm run build:packages` compiles for that target. **Rarity is normally the whole of the
argument for this rule** — storing a *common* variant buys density and pays a row
push plus a hop on the majority of the traffic, so it has to be
measured rather than assumed (`Statement`'s last two heads are the one place it was,
and paid).

**The second rule needs no rarity, because it adds no allocation at all: an inline
slot whose value the producer has already placed is a COPY OUT of the store, not the
place the node lives.** The expression parser threads `ExprId` all the way up its Pratt
ladder, so a by-value `Expression` container field would copy the node *out* of its own
row into the container's slot, while an `ExprId` field keeps the row the parser already
pushed — *removing* work on 100% of the traffic instead of adding it. The two list-element containers
whose own width was two such slots take it:

- `Property` (an object literal's `key: value`, and a destructuring pattern's, which
  reuses the same struct) is **20 B** — so `ObjectProperty` is 20 and
  `ObjectPatternProperty` 24 (a tag beside its two 20 B arms).
- `VariableDeclarator` is **20 B**.
- every `Expression`-holding `Statement` head takes it too, an `ExprId` costing 4 B where the
  value would cost the node: `ExpressionStatement` holds its id alone, `IfStatement`
  its test's id beside its branches' statement ids, `SwitchStatement` an id and its case
  slice, `SwitchCase` (which keeps its own span) **20**,
  and `ReturnStatement` / `ThrowStatement` an `Option<ExprId>` (their spans on
  `Statement`'s header). `CatchClause` is the one that does *not*: its `param`
  is built by the parser as an owned value rather than through the spine, so an
  id there would add a row instead of removing a copy — and `CatchClause` is reached
  only through an `Option<CatchId>`, so its width sets nothing.
- the Svelte AST's embedded expressions take it too: a template `{expr}`, every block head
  (`{#if}`'s test, `{#each}`'s iterable, context and key, `{#await}`'s expression and its
  `{:then}` / `{:catch}` bindings, `{#key}`, `{#snippet}`'s name), the `{@html}` /
  `{@render}` / `{@const}` / `{@attach}` tags, every directive's expression and a spread
  attribute hold `ExprId` (`Option<ExprId>` where it may be absent). So `ExpressionTag` —
  the element of every attribute value — is **12 B**, `AttributeNode` **56** and
  `FragmentNode` **84** (56 and 80 on wasm32), the latter set by `SnippetBlock`. The binding
  *patterns*
  among them (`{#each}`'s context, the `{:then}` / `{:catch}` bindings, `{@const}`'s id) are
  built by the TypeScript side as stored rows — converted from an expression, with an
  annotation appended as a superseding row — and every identifier the Svelte parser
  synthesizes (the `bind:value` / `class:name` shorthand, the `{name}` attribute) is pushed
  the same way. These fields set the width of `FragmentNode` and `AttributeNode`, which are
  run elements and are built by value at every level of the recursive parse (the block and
  tag parsers return `Result<FragmentNode>`, and `parse_children` wraps each parsed element
  in one), where `CatchClause`'s width reaches nothing past its `Option<CatchId>`.
  `{#snippet}`'s parameters are a value run, and `{@debug}`'s identifiers an id list.
- the expression LISTS whose elements come off the ladder take it per element: call and
  `new` arguments, sequence and template-literal expressions are `Run<ExprId>`, and
  array-literal and array-pattern elements `Run<Option<ExprId>>` (a hole stays `None`; the
  `Option` is niche-packed) — a 4 B element where a by-value one is the whole `Expression`
  (32 B on both targets). A spread element, built fresh rather than returned by
  the ladder, is pushed once to join them. The parameter lists are value runs (`Run<Expression>`),
  which are rows of the expression store: their elements are built by the parser as
  values (a binding pattern, or an expression converted to one), so an id list would add
  a hop for no row saved.
- `Statement`'s own edges and lists hold ids: an `if`'s branches, a loop's, a `with`'s or a
  label's body and an `export`'s declaration are `StmtId` (`Option<StmtId>` where absent), and
  the statement bodies `Run<StmtId>`. A statement parser returns its node by value and
  the caller pushes it once it has read what it needs (a directive prologue marks a
  statement before the push), so every statement is a row and an edge or list element
  costs a 4 B id where it cost a pointer or the whole node.

**The one exception to "rarity is the whole of the argument".** `ImportDeclaration`
(6.8–11.7% of statements) and `ExportNamedDeclaration` (2.4–4.0%) are common and stored
anyway: a stored head's construction copies into its store the bytes it would otherwise move
into the enum, so the cost is one row push and the return is 24 bytes off every other statement
slot. `TryStatement` (36 B inline) and `LabeledStatement` (24 B) are stored together: with only
`TryStatement` stored, the 24 B `LabeledStatement` fills the 24 B kind and rustc niches the tag
into its label's bools, a decode on every statement `match`. That leaves every payload at most
20 B. The trade is settled by measurement, not rarity — the one place in the three enums.

**`Expression` and `Statement` are headers over their variants** —
`struct Expression { span, kind: ExpressionKind }` and `struct Statement { span, kind: StatementKind }`,
each kind 24 B (an explicit tag beside a payload of at most 20, held there by the tag pin
beside the enum) — so a span read is a field load, not a dispatch. A variant carries no span of
its own unless some node also holds its type outside the header (`Identifier`, `Literal`,
`RestElement`, `SpreadElement`, `UnaryExpression`, `FunctionExpression`; `VariableDeclaration`,
`BlockStatement`, `FunctionDeclaration`, `TSDeclareFunction`, `ClassDeclaration`,
`TSInterfaceDeclaration`, `TSModuleDeclaration`); those are wrapped only through the `from_*`
constructors, which take the header's span from the node's own. Both spans are `pub` and stay
equal because that is the only way the wrapped form is built, and no span is written after
construction but the parameter parser's `?` / `: T` extension, which lands on array and object
patterns. A debug build asserts the agreement on each `Statement::span()` read for the two
statement payloads held inline. Both headers are 32 B on wasm32 too.

`parse_expression` / `parse_assignment_expression` are the entry points these fields are
filled from. The read side does pay one indexed load per `prop.key` / `decl.init`, which is why the trade is settled by
measurement rather than by argument; measured, the parse-side copies removed and the
narrower list element dominate it.

The fat inline nodes carry no by-value-return penalty in the **expression**
recursion either: each node is pushed into the store and threaded up the recursive
descent **by id** (every `parse_*` on the expression ladder returns an `ExprRet`, an
`ExprId` widened to a word on 64-bit), so the recursion moves a word regardless of node
size. The return stays two scalars end to end: with `Error` boxing its own payload,
`Result<ExprRet, Error>` is two words, which x86-64 returns in two registers. Nothing
rides beside the id — a paren-stripped operand's paren-inclusive extent is not a field
but the tokens its parse consumed (from the token current when the parse begins to the
previous token's end when it returns), because even a narrow `{ExprId, u32, u32}` is a
three-field aggregate returned through an sret stack slot. (wasm32 returns every
`Result` through a slot either way.) The id buys the *caller's frame* as much as the
return: an arm holding a node by
value reserves its bytes at every recursion level, whichever arm the dispatcher takes,
so the choice sets the stack a level costs rather than throughput — and with it the
margin the depth limits keep ([cli.md §Recursion Depth](./cli.md#recursion-depth)). So parse recursion is never the reason
to store a fat variant — the density rule is; a narrower enum widens the depth margin only as a
side effect.

**Still open (separate axis):** a struct-of-arrays layout (one column per field, as Zig's
`MultiArrayList`) over the same ids — a separate question from the row stores, which keep
each node's fields together.

#### Working with the stores

The invariants live in rustdoc (`tsv_lang::store`, each crate's `ast/stores.rs` and `ast/view.rs`);
what a contributor does with them:

- **Read through the view, in place.** Take rows by reference from an accessor
  (`view.expr(id)`), never `*view.expr(id)` into a local you will key a memo by. A by-value
  read compiles (rows are `Copy`) and is fine for reading fields; it is wrong only as a key.
- **Adding a field: pick the form by who produced the value.** A child that is recursive, or
  rare and wide, is an id into its type's store. A list whose elements are already store rows
  (the ladder returned their ids) is an id list (`Run<ExprId>`). A list whose elements the
  parser builds as values and nobody else holds is a value run (`Run<T>`) built on `T`'s scratch
  stack. Everything else stays inline by value. Text that is not the source's own bytes goes in
  the family's pool (`PoolText<F>`); text that is goes nowhere — read `span.text(source)`.
- **Pushing a row.** Bind the `Copy` fields you need (ids, spans, flags) before the push, build
  the row in a local and push it; no borrow of a store survives a push (the borrow checker
  enforces it — do not answer it with a `clone`).
- **Lists are LIFO scratch frames.** Mark the scratch top, push elements, flush the frame into
  the store as one block when the list closes (`ListMark`, `MarkGroup` for many at once). A
  speculative parse's checkpoint carries the scratch tops, so a rewind drops what it pushed.
- **Writing from another crate** goes through `tsv_ts::__private`'s sealed `MintRow` /
  `MintList`, and from a Svelte host through `tsv_svelte::__private::with_ts_stores`, a closure
  that guarantees the stores are put back.
- **Handles die with their parse.** Nothing id-, run- or pool-shaped outlives its document or
  crosses to another store instance — a nested parse during format included.
- **A store is not the tree.** Replaced rows are orphaned, never removed, so enumerating a
  store visits dead rows; walk from the root.

#### Changing an AST shape: the checklist

For any change to a row, a store or an accessor:

1. **Identity.** Fixtures, `corpus:compare:*`, both parse wires and the audits are
   byte-identical unless the change means to move them; when store code moved, also run a
   build with `_internal_store_check` (`npm run test:audits`, and the corpus-profile audits,
   which carry it).
2. **Each field keeps its encoding** — decoded (pool text), verbatim (`span.text`) or
   span-identity ([Model Fidelity Principle](#model-fidelity-principle)). Dropping a span
   silently un-decodes a field.
3. **No silent row copy as a key** (above), and prove a change that could add copies by
   per-symbol `.text`, not by argument: a `derive(Clone)` on a `Copy` type is `*self`, and a
   generic helper moved across crates changes what LLVM outlines.
4. **No clone to appease the borrow checker** — restructure the push.
5. **Scratch flushes are unit-tested at the primitive** — interleaved same-type frames, an
   empty frame, a run of one.
6. **Width on both targets.** Re-pin the size asserts (`ast/mod.rs` for 64-bit, `tsv_wasm`'s
   `layout.rs` for wasm32); check every `Option<Id>` / `Option<Run>` / `Option<PoolText>`
   keeps its niche; and run `npm run type-niches` before and after and diff the boards — a
   narrowing that hands an enum that **holds** the narrowed type its tag niche costs a decode on
   every `match`, at an unchanged size no pin sees. The board covers the lexers', parsers' and
   printers' enums too, so run it when one of those gains or widens a payload. The explicit
   tags pinned today: `ExpressionKind`, `TSType`, `StatementKind`, `CssBlockChild`, `CssValue`
   and `AttributeNode` (every target), `FragmentNode` (64-bit only); each enum's doc comment
   says why.
7. **Gates beyond `check`** (which runs `fuzz:audit:debug`, `scan:audit` and `test:depth`, whose
   margin shrinks when a frame grows) for a parse- or wire-path change:
   `build:packages` + `validate:artifacts` (the wasm size bands), and `perf:ab` with its one-shot rows — plus, for a
   wire-path change, the wire-writer A/B ([performance_method.md §Gating a wire-writer
   change](./performance_method.md#gating-a-wire-writer-change)), since `perf:ab`'s graded rows time no
   wire write.

A sealed trait seals its **methods** only if they take an argument type the owning crate alone
can build: another crate can still call a sealed trait's methods through a generic bound
(`fn f<T: Sealed>() { T::m() }`). `MintRow` / `MintList` are sealed that way: their supertraits'
accessors take a `Seal` only `tsv_ts` can build.

### Red-Green Trees (Deferred)

No red-green tree infrastructure, and none planned.

**Rationale:** Red-green adds complexity to the parser and every consumer, and what it buys is structural sharing across edits: incremental reparse and incremental type checking inside an editing session. tsv does not design for editing-time tools — no language server is planned, and the tools after the formatter are batch static analysis over complete files, where a full parse is already cheap (see [performance.md](./performance.md) for measurement methodology).

**Reopen** only if a tool that must hold many versions of one file appears.

**A CST stays an additive layer, never a cost to the format build.** The formatter never needs one: it re-derives layout, and a CST's fidelity pays off only in tools no format artifact ships (lint with autofix). Because the printer reads the retained source, what a CST needs already exists as precise spans over that source, so a CST is a re-tokenize within spans plus trivia attachment, behind its own feature the way `json` keeps the wire writers out of the format build. What keeps that true:

- **Every node's span is complete and precise**, raw leaves included: spans are the reconstruction substrate, and rotted spans turn a CST into a parser rewrite.
- **Raw versus semantic is decided per field**, so the format AST is lean on purpose rather than half-lossy.
- **When a CST lands, the AST derives from it or a second path is feature-gated** — the grammar is never duplicated into the format build, which would grow the artifact and let two parsers drift.

**Structured CSS preludes are the deferred instance.** `@supports` and `@container` preludes parse into one condition vocabulary (`ConditionQuery`), while `@media` stays a raw string the printer wraps at `and` / `or`, and a condition part is still normalized text apart from a `selector()` argument, which parses as the selectors it is. The wire is a raw prelude string either way, as `parseCss` emits it, so the structure serves only the printer and a future linter. The spec-grounded target, when a consumer needs queryable preludes: `<media-condition>`, `<supports-condition>` and `<container-query>` are isomorphic (`not X | X [and X]* | X [or X]*`, where `X` is a nested condition, a feature, or `<general-enclosed>`), so one condition tree with one parser and one wrapping printer serves all three; `<general-enclosed>` is the spec's forward-compatible leaf and the per-prelude fallback, so unknown features round-trip verbatim; media features keep the spec's boolean, plain and range forms (two-sided ranges included) with a prelude-local value type for `<ratio>`, never a ratio arm on `CssValue`, which would reach every `/` in declaration values; and `@media`'s type-query form (`[not | only]? <media-type> [and <condition-without-or>]?`) is a second alternative beside the condition. The risk is carrying comment positions through the structured nodes. Its cost lands in the format build too, so price the size delta when it is built.

### Shared Parser, Divergent Tools

Share parser and AST across tools; let each tool add its own layers:

```
┌─────────────────────────────────────────────────────┐
│                    Shared Layer                     │
│  - Lexer (tsv_*/lexer/)                            │
│  - Parser (tsv_*/parser/)                          │
│  - Internal AST (tsv_*/ast/)                       │
│  - Wire-JSON writer (tsv_*/ast/convert/write*)     │
│  - Comment helpers (tsv_lang/comment)              │
└─────────────────────────────────────────────────────┘
                         │
         ┌───────────────┼───────────────┐
         ▼               ▼               ▼
   ┌───────────┐   ┌───────────┐   ┌───────────┐
   │ Formatter │   │  Compiler │   │ Analysis  │
   │           │   │           │   │           │
   │ printer/* │   │ HIR/IR    │   │ binder    │
   │ (current) │   │ codegen   │   │ checker   │
   └───────────┘   └───────────┘   └───────────┘
```

**Rationale:** Formatter is stable; compiler needs transforms/codegen that formatter doesn't; static analysis needs name and type resolution that neither does. Each tool optimizes for its needs.

### One Walk, Two Products: the Strip and the Import Records

The type strip ([strip.md](strip.md)) and the import records ([imports.md](imports.md)) are
one walk over the internal AST (`tsv_ts/src/strip/walk.rs`), run in a **mode** chosen at the
call: `Strip` collects the strip's edits and no record, `Imports` the records and no edit,
and `StripAndParseImports` (`tsv_ts::strip_and_parse_imports`) both, from one parse. The
walk already visits every node a record comes from — each import and export declaration, every
`import(…)`, the import-equals it refuses — and already knows which subtrees are types and
which code is ambient, so a record is a push at an arm it has; a second walker would restate
those decisions and could drift from them. Where the two products differ the mode decides: an
`Imports` walk descends into the four value subtrees the strip refuses without walking (an
enum's initializers, a value namespace's body, an `export =` operand, a regrouping assertion's
operand), since their imports run all the same (a `StripAndParseImports` walk need not: a refusal
returns no records).

The mode is a runtime value, not a type parameter, so the walk is compiled once: a build
carrying both the strip and the records (`@fuzdev/tsv-wasm`, `@fuzdev/tsv`) carries one copy of
the walk, not two monomorphized ones, and a strip-only call collects no record, nor tracks module
syntax. The records are a full parse's, not a scan's; a byte scanner, if one ever ships, would be
a faster producer of the same record type, with this walk as its oracle.

### Positioning vs. oxc and Biome

The closest Rust projects embody the alternative shapes, which makes the trade-offs concrete:

- **[oxc](https://github.com/oxc-project/oxc)** is single-language (JS/TS). Its signature
  choice — one central `oxc_ast` crate shared by parser, linter, transformer, minifier, and
  formatter — answers a different question: many _tools_ sharing one language's AST. tsv does
  the same per language (see [Shared Parser, Divergent Tools](#shared-parser-divergent-tools));
  the per-language crate split is the multi-language question oxc never faces. Allocation
  diverges here: where oxc bump-allocates lifetime-threaded (`&'arena`) types, tsv's
  TypeScript, CSS and Svelte trees hold ids and runs into stores with no lifetime at all —
  and it keeps an **inline-by-value node layout** (not size-minimized
  via boxing/indirection, which regressed its traversal-bound formatter; see
  [Nested AST](#nested-ast-in-stores-inline-by-value-recursive-edges-by-id)),
  stays `unsafe_code = "forbid"`, and recovers source text via `span`
  slices rather than zero-copy atoms. The other convergences are just as real: u32 spans,
  detached comments stored flat on the program, concrete types without dyn dispatch,
  prettier-style doc IR.
- **[Biome](https://biomejs.dev/)** is multi-language like tsv and chose the centralized shape
  tsv rejects: a shared red-green CST (rowan) with unified formatter infrastructure across
  languages, comments attached to tokens as trivia. tsv instead keeps concrete per-language
  ASTs with detached comments, plans no red-green tree (see
  [Red-Green Trees](#red-green-trees-deferred)), and gets link-level tree-shaking per artifact
  in exchange.

## Open Concerns

Issues that need architectural decisions before building future tools.

- **Scope/symbol resolution** — The shipped ASTs are syntax-only; meaningful linting requires name resolution. The experimental `tsv_check` binder (`crates/tsv_check`, consumed only by `tsv_debug`) is the candidate answer, but nothing shipped links it. *(When: before linter.)*
- **Error recovery** — None for TypeScript / JS or Svelte, by decision: those parsers stay fail-fast. Recovery there is heuristic, every consumer assumes a complete tree, and no planned tool reads a partial one. CSS is the open case, because its recovery is specified: full CSS-spec compliance needs CSS Syntax 3 §5.5 (drop the bad rule, keep parsing), see conformance_svelte.md §CSS Parser Scope & Error Model. *(When: for full CSS-spec compliance.)*
- **Source maps** — A shipped compiler must map output positions to input; the experimental `tsv_svelte_compile` emits none. How do spans survive transforms? *(When: before the compiler ships.)*

## References

- [Flattening ASTs](https://www.cs.cornell.edu/~asampson/blog/flattening.html) — Adrian Sampson on arena patterns (context for Nested AST decision)
- [Zig Parser](https://mitchellh.com/zig/parser) — Mitchell Hashimoto on Zig's MultiArrayList AST
- [Prettier Technical Details](https://prettier.io/docs/en/technical-details) — comment attachment heuristics
- [OXC AST](https://github.com/oxc-project/oxc) — central shared AST + arena allocation in Rust (the contrasting design; see [Positioning vs. oxc and Biome](#positioning-vs-oxc-and-biome))
