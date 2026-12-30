# tsv changelog

Covers the packages published from this repo — the crates.io crates and the npm packages
`@fuzdev/tsv-format-wasm`, `@fuzdev/tsv-parse-wasm`, and `@fuzdev/tsv-wasm`, plus the native
N-API set (`@fuzdev/tsv` and its `@fuzdev/tsv-<triple>` platform packages). All move
together at the `Cargo.toml [workspace.package]` version.
Each `## Unreleased` section must be non-empty and carry a
`<!-- bump: patch|minor|major -->` marker; `npm run release --
--wetrun --bump <level>` requires `<level>` to match it, then stamps the section
(marker removed) into the released version's section and seeds a fresh empty
`## Unreleased` (reset to `bump: patch`) for the next cycle.

## Unreleased
<!-- bump: minor -->

- **breaking** fix: both `tsv` CLIs read `.js`, `.mjs` and `.cjs` files as JS, where they read
  TypeScript: `f(a < b, c > (d))` passes two comparisons, which formatting could rewrite into
  something else. A call's type arguments are no JS, so `f<T>()` is an error there and `f<T>(x)`
  reads as comparisons: name such a file `.ts`. Type annotations are still accepted
- **breaking** fix: a Svelte component with no `lang="ts"` is read as JS wherever JS and TypeScript
  read the same text differently, as in Svelte: `f(a < b, c > (d))` passes two comparisons, which
  formatting could rewrite into something else. Type arguments that JS has no reading for
  (`new Map<string, number>;`) now reject there. A `<script>` whose own `lang` or `type` says
  TypeScript is still read as TypeScript
- feat: `dialect: 'js' | 'ts'` says whether a source is read as JS or TypeScript, `'ts'` by
  default: an option of the npm packages' `format_typescript`, `parse_typescript` and
  `parse_imports_typescript`, and in `tsv_ts` a `Dialect` that `FormatOptions`, `ImportsOptions`
  and `JsonOptions` take, and that `Dialect::from_extension` reads off a path that names one
- feat: `--parser js` reads the source as JS in both `tsv` CLIs, for `format` with `--content` or
  `--stdin` and for `parse`; `tsv parse a.js --parser typescript` reads the file as TypeScript
- fix: formatting a Svelte component no longer changes which language Svelte reads it in, by
  reordering its sections or requoting a string that holds a `<script lang=…>`
- fix: formatting keeps parentheses that carry meaning in more places, such as around a
  function that starts a statement (`(function () {}).call(this)`), a `>` operand behind an
  open `<`, and an optional chain under a called `!`
- fix: formatter output matches Prettier in more call, assignment and member chain layouts,
  and comments and `format-ignore` directives keep their place in more positions
- fix: the parser accepts more valid TypeScript comparisons and shifts it misread as type
  arguments, and more arrow functions
- fix: in CSS, an unquoted `url()` reads as one token, so a `)` or `/*` beside one no longer
  rewrites the url or drops what follows it; an `@supports` prelude that leaves a group open
  behind a url with parentheses of its own is rejected, as it was behind a plain url, and so are
  some such `@import` preludes
- fix: a CSS value holding a comment or a wide function breaks at the print width

## 0.13.0

- **breaking** feat: `tsv_ts`'s `*_with_goal` functions and `Formatter::format_with_goal` are
  `*_with(source, options)`, the goal named by `FormatOptions`, `StripOptions` or
  `ImportsOptions` (`::new().goal(g)`), as `parse_to_json_with` takes `JsonOptions`
- **breaking** feat: `tsv_ts`'s strip refusal is `StripError::Refused` with
  `construct: StripRefusedConstruct`, as in the npm packages (were `Unsupported`,
  `UnsupportedConstruct`)
- **breaking** feat: an `ImportRecord`'s `type_only` and `phase` are `Option<TypeOnly>` and
  `Option<ImportPhase>`, dropping `TypeOnly::No` and `ImportPhase::None`; their `as_str`
  returns `&'static str`
- **breaking** feat: in the npm packages, each Svelte and CSS options type is named for its
  language, as the TypeScript ones are: `SvelteFormatOptions` / `CssFormatOptions`,
  `SvelteParseOptions` / `CssParseOptions` and `SvelteImportsOptions` (were `FormatOptions`,
  `ParseOptions`, `ImportsOptions`); types only, no runtime change
- feat: `tsv_ts::Error` implements `From<StripError>`, so `?` carries a strip's failure into
  `tsv_ts::Result`
- fix: formatting Svelte text after inline elements is stable in one pass, and a short element
  keeps its line when the text after it wraps
- fix: formatter output matches Prettier in more member chain, callback, ternary, logical
  operand and function composition layouts, and an emoji presentation sequence or keycap
  measures two columns
- fix: the parser accepts more valid TypeScript, including regexes it misread as division and a
  decorated rest parameter, and in Svelte a bare sequence as an `{#await}` head or before an
  `{#each}` binding (`{#each a, b as item}`)
- fix: `@fuzdev/tsv-wasm`'s `tsv` bin no longer reports a file as an error when the format
  worker that failed had already formatted it
- fix: the size cap's error says `Source too large`, not `File too large`
- fix: the Rust crates' `Error` debug-prints as its public kind, message and span
- perf: `parse` in `@fuzdev/tsv` is faster and allocates less

## 0.12.0

- **breaking** fix: code that parsed at 0.11.0 and now rejects, as tsc or Svelte does — a
  parenthesized pattern in a destructuring assignment (`({ a }) = x`), a keyword spelled with
  an escape where it acts as the keyword (`x = \u0074his`), malformed import-type options
  (`import('m', a, b)`), and in Svelte a space between `/` and `>` (`<div/ >`) and an invalid
  component name (`<A.b-c />`)
- **breaking** fix: a Svelte tag with a hyphen and either a leading capital or a dot after the
  hyphen (`<Foo-bar>`, `<a-b.c>`) parses as a `RegularElement`, as in Svelte, not a `Component`
- fix: formatting an `{#each}` with no `as` no longer changes its meaning or breaks it when
  the expression ends in a type assertion or is an assignment
- fix: the parser accepts more valid TypeScript arrow functions

## 0.11.0

- **breaking** feat: in the npm packages, a strip refusal is `kind: 'refused'`, as a format
  refusal is, typed `StripRefusedError` with `construct: StripRefusedConstruct` (were
  `'unsupported'`, `StripUnsupportedError`, `StripUnsupportedConstruct`)
- **breaking** feat: in the npm packages, a source past tsv's depth limits returns
  `kind: 'too_deep'` (`TooDeepError`) from every parse, format, strip and imports export, where
  it was `kind: 'parse'`, and `format_typescript` / `format_css` are typed
  `FormatResult<TsvParseError | TooDeepError>` (only `format_svelte` can return `'refused'`);
  both CLIs still print a depth refusal as a parse error
- **breaking** feat: `parse_imports_<lang>` returns its records under `records`
  (`{ok: true, hasModuleSyntax, records}`), not `imports`
- **breaking** feat: `reconstruct_locations(source, ast, options?)` takes the source first, as
  `create_locator` does; a call in the old order throws a `TypeError`
- **breaking** feat: the CLI refuses more than one of a file path, `--content` and `--stdin` on
  every command (exit 2); `parse` used to ignore the path and `--content` used to win over
  `--stdin`
- feat: `tsv --help` prints one text from the native CLI and the npm `cli.js`, with each
  command's inputs and exit codes, and `cli.js` takes `--parser ts` as the native CLI does
- feat: `strip` refuses an `abstract` class as the lone body of an `if`, a loop or a `with`
  (`abstract_class_body`), which it blanked to a class declaration no JS parser accepts
- **breaking** fix: code that parsed at 0.10.0 and now rejects, as tsc does —
  `export default a, b`, `export = a, b`, `for (x of a, b)` and a bare `??` / `||` / `&&` mix
  (all four printed back with added parentheses), a second `default:`, `for await` outside an
  async context, a destructuring declaration without an initializer, a lexical / function /
  class declaration as a single-statement body (Annex B `if (a) function f() {}` included), a
  labelled bodiless function, and `return` in a class static block
- **breaking** fix: `f<T> as T` / `f<T> satisfies T` parse as tsc reads them, an assertion
  over the instantiation `f<T>` (acorn-typescript, which tsv followed, reads a comparison and
  rejects them), so `strip` erases them; `f<T> as [T]` and `f<T> as -1` change from a
  comparison to an assertion, and `f<T> as;` is a parse error
- **breaking** fix: a `//` in CSS (`.css` and `<style>`) fails with
  `CSS has no '//' comments; use '/* ... */'`, and a stray token where a style rule's block
  expects a declaration or a nested rule (`a { / color: red; }`, `a { %top: 1px; }`) with
  `Unexpected token in rule block` — both were skipped, which turned a line browsers drop into
  a live declaration; a stray `;` is discarded in an at-rule's block as in a style rule's, and
  a leading `||` opens a nested rule instead of being dropped
- fix: the formatter settles in one pass on more callback and type-literal layouts, and keeps
  more comments where the author wrote them
- perf: parsing and formatting are faster in every language
- perf: `parse` in the npm packages is faster

## 0.10.0

- **breaking** feat: the npm parse's regex and BigInt `Literal.value` are acorn's: a `RegExp`
  (`null` where the runtime cannot build it) and a `bigint`, no longer `{}` and the digit
  string; `JSON.stringify` of a tree holding a BigInt now throws, as acorn's does — the CLI, the
  C FFI and the Rust crates keep the JSON wire
- feat: formatter output follows Prettier 3.10 (parens around instantiation operands and
  `a < b` under `>`, hung `yield` / sequence operands, `;` after `prettier-ignore`d statements,
  blank lines between dangling comments, test calls that hold a comment) and
  prettier-plugin-svelte 4.2, whose element-content layout tsv already used
- feat: `strip` places the class body's redundant `;` as ts-blank-space 0.10 does
- fix: the parser accepts more valid Svelte; the formatter keeps more comments where the author
  wrote them, and the spacing around `+` / `-` in every CSS math function

## 0.9.0

- **breaking** feat: in `@fuzdev/tsv` and `@fuzdev/tsv-wasm` the parse family
  (`parse_<lang>`, `reconstruct_locations`, `create_locator`, the AST and parse types) moves
  from the root to the `./parse` subpath (`@fuzdev/tsv-parse-wasm` keeps it at its root too);
  `parse_<lang>` decodes a binary tape, a faster route to the same tree; in the WASM packages
  `./parse` also carries `init`, `init_sync` and `reinstantiate`
- **breaking** feat: the npm packages drop `parse_<lang>_json` and its types —
  `JSON.stringify(parse_<lang>(source).ast)` is the same wire; the CLI, the C FFI and the Rust
  crates keep the JSON wire
- **breaking** feat: with `{locations: true}`, `loc` comes right after `end` and a Svelte
  `name_loc` right after `name`, as `tsv parse --locations` writes them (values unchanged);
  `reconstruct_locations` still appends them last
- **breaking** feat: the parse wire's key order is tsv's own, one order per node type; keys,
  values and key presence still match Svelte's parser, except that comments in an
  `async <T>(…) =>` head attach as that one order places them
- **breaking** feat: the import and export nodes take one full ESTree shape in every document:
  `importKind` / `exportKind`, `attributes` and `phase` are always present, and a dynamic
  `import()`'s second argument is `ImportExpression.options` (`null` when absent), not
  `arguments`
- **breaking** fix: the callee of an optional call with type arguments (`a.b?.<T>(x)`) is no
  longer marked `optional: true`
- **breaking** chore: the published AST types (`tsv_ast.d.ts`) are generated from a schema
  and narrowed to what the wire emits: `AttributeText` is gone (`AttributeValue` is
  `Text | ExpressionTag`), `RootComment` drops `'CSSComment'`, `TSDeclareMethod.id` is
  `null`, and `TSMethodSignature.kind` and `Attribute.value` are required
- **breaking** chore: the AST types name the named-import node `ImportSpecifier`, as ESTree
  does (`ImportDeclaration.specifiers` holds `ImportDeclarationSpecifier`); give each closed
  vocabulary (operators, every `kind`, `importKind` / `exportKind`, `accessibility`, …) its
  literal union; and declare one interface per Svelte element `type` (`RegularElement`,
  `Component`, `SvelteElement`, …), so a `type` check narrows — `SpecialElement` and
  `ElementLike` are their unions, and `Element` is gone
- **breaking** chore: the strip types name a refusal's `construct` type
  `StripUnsupportedConstruct` (was `StripUnsupportedKind`)
- **breaking** fix: an unknown functional pseudo-class keeps an argument that is not a
  selector list (0.8.1 formatted `a:foo(1 + 2)` to `a:foo`); an empty argument (`a:foo()`), an
  unmatched bracket, or a bad url or string inside one is now a parse error
- **breaking** fix: `accessor` on a class method (`accessor m() {}`) and `async` before a
  class index signature are parse errors, as tsc and Prettier have them; 0.8.1 formatted both
  with the keyword dropped
- **breaking** fix: `<svelte:options>` is checked as Svelte's parser checks it — an unknown
  option, a value of the wrong kind or an invalid `customElement` tag name is a parse error
- **breaking** feat: in Rust, `Error::span()` and `StripError::span()` return `Option<Span>`
  (`tsv_lang`'s byte range, re-exported by each language crate; `.range()` gives the old
  value), `ByteSpan`, `Span::extract` and `Span::combine` are gone, and
  `strip_with_imports[_with_goal]` is renamed `strip_and_parse_imports[_with_goal]`
- **breaking** chore: the minimum supported Rust version is 1.100

- feat: `tsv_ast.d.ts` types the CSS tree (`CSSRule`, `CSSAtrule`, the selector nodes, plus
  `CSSSimpleSelector` and `CSSNode` aliases) where it was `unknown[]`
- feat: a `format-ignore` or `prettier-ignore` comment at the end of a TypeScript statement's
  or `case` clause's line keeps that statement or clause verbatim; it did nothing there
- feat: class members and type parameters accept repeated and reordered modifiers
  (`static public readonly x`, `<const const T>`), formatted once each in canonical order
- feat: `@fuzdev/tsv` refuses a platform package from another release at load, naming both
  versions
- feat: an internal panic in `@fuzdev/tsv`'s addon throws an `Error` whose message is
  `panic: ` and the panic's message
- perf: parsing and formatting are faster, and native builds use less memory
- perf: `tsv format` walks directories on the threads not busy formatting, so `--check` and
  `--list` over a large tree finish sooner
- perf: `@fuzdev/tsv`'s `tsv` bin starts sooner, and on Node 26.1+ and Bun (not Windows) it
  replaces its own process with the native CLI instead of spawning it, so a signal sent to it
  reaches the CLI
- perf: long runs of `<` / `<<` operands (flag enums, lists of comparisons), and of block
  comments or Svelte `{…}` tags on one line (bundler `/* @__PURE__ */` output), parse and
  format in linear time
- perf: the Rust free functions (`format`, `parse_to_json`, `strip`, `parse_imports`) reuse
  per-thread working memory, keeping each reused buffer only while it holds at most 1 MiB,
  released when the thread exits
- perf: every script in the npm packages is ASCII, so `./parse` imports faster
- fix: the parser accepts more valid TypeScript, CSS and Svelte and matches the canonical
  trees and error positions in more places; the formatter keeps more comments and blank
  lines where the author wrote them, leaves a CSS number or escape as written where
  rewriting it would change how it reads, and fixes many rare layouts
- fix: `@fuzdev/tsv` returns a failed result as an object of the caller's realm, so a
  `node:vm` caller (vitest's `vmThreads` / `vmForks` pools) can compare it like any other
- fix: the JS `tsv` CLI exits 2 with an error line when its engine fails to load, instead of
  1 (which `format --check` means as "would change")
- chore: the npm packages no longer list Deno as a supported runtime
- chore: the internal TypeScript, CSS and Svelte ASTs live in per-document stores named by
  typed ids, with decoded text in a pool, instead of bump-arena references; formatted output
  and the parse wire are unchanged, the hidden Rust `ast` / `__private` items change shape
  with it, and the crates no longer depend on `bumpalo`

## 0.8.1

- feat: import records — `parse_imports_typescript(source, options?)` and
  `parse_imports_svelte(source, options?)` in `@fuzdev/tsv` and `@fuzdev/tsv-wasm` list
  each static import, re-export, dynamic import and `import x = require()` with its spans,
  decoded specifier and type-only verdict, plus whether the source uses module syntax; in
  Rust, `tsv_ts::parse_imports`, `tsv_svelte::parse_imports`, and
  `tsv_ts::strip_with_imports` for stripped output and records from one parse
- perf: the native `tsv` CLI and N-API addon in `@fuzdev/tsv` ship profile-guided (PGO)
- feat: CSS accepts Tailwind v4's `*` wildcard in custom property names (`--color-*: initial`)
- fix: the parser accepts more valid TypeScript and matches acorn's tree in more places; the
  formatter keeps more meaning-carrying parens, `prettier-ignore`d type members verbatim, and
  more comments where and in the order the author wrote them

## 0.8.0

- **breaking** chore: GitHub Release checksums are `SHA512SUMS` (`sha512sum -c`), not `SHA256SUMS`
- **breaking** feat: the `IgnoreStack` binding methods change: `pop_tsv()` is renamed
  `pop_override()`, and `classify_dir` / `should_format_file` drop their `name` argument,
  reading it off the path
- **breaking** fix: a usage or read error exits 2 on both CLIs, not 1 — a malformed command
  line (an unknown flag, a missing value, an extra positional, `--version` beside a
  subcommand) in every command, and `parse`'s own (a missing `--parser`, a bad
  `--source-type`, an unreadable file); `parse` keeps 1 for input that does not parse, as
  `format --check` keeps it for "would change" and `strip` for "refused"

- feat: the Rust crates publish to crates.io — `cargo install --locked tsv_cli`, or
  `cargo binstall tsv_cli` for the prebuilt binary; their API is reshaped for it
  (`Error` replaces `ParseError`) and the AST is no longer part of the public API
- chore: the npm packages declare the WHATWG named-reference table's license,
  `0BSD AND BSD-3-Clause`

- **breaking** fix: code that parsed at 0.7.1 and now rejects, as tsc does — `void` as a name
  after `new`, `@` or `extends` (`new void`), a method or accessor in an object assignment
  pattern (`({ f() {} } = x)`), a modifier on a class static block (`public static {}`), a
  decorator on a constructor, and a member access after `export default @dec class Foo {}`
- fix: decorators on a class static block or index signature are kept — the formatter dropped
  them — and the AST carries them as `decorators` (`StaticBlock`, `TSIndexSignature`)
- fix: deeply nested or very long chained input is refused with a parse error instead of
  overflowing the host's stack
- fix: formatting deeply nested ternaries, callbacks, member chains, template literals and
  parenthesized conditional types, and parsing very long member chains, no longer take time
  and memory that grow faster than the input
- fix: an ignore pattern with several `**` no longer takes exponential time to match
- fix: parser and formatter fixes across TypeScript, CSS and Svelte edge cases, comment placement,
  layout and error messages

## 0.7.1

- fix: formatting nested callbacks that follow another argument (`a(l, (x) => b(l, (y) => …))`)
  no longer takes time exponential in the nesting depth when the innermost body has a comment
- fix: formatter output matches Prettier in more call, member chain, arrow and type layouts

## 0.7.0

- **breaking** feat: `parse_<lang>`, `parse_<lang>_json` and `format_<lang>` return a result
  instead of throwing, as `strip_typescript` does: `{ok: true, ast | json | code}` or
  `{ok: false, error}`. `error` is a plain object shaped like an AST node —
  `{kind, message, frame, start, end, loc}`, `message` the one-line summary and `frame` the
  excerpt and caret — with `kind: 'parse'` for a syntax error and `'refused'` for
  `format_svelte`'s one refusal (a lone CR in an in-tag `//` comment). Argument errors and
  positionless engine failures (the size cap, a trap) still throw. `TsvSyntaxError` is replaced
  by `TsvParseError`, and every error type extends `TsvError`
- feat: type stripping — `strip_typescript(source, options?)` in `@fuzdev/tsv-wasm` and
  `@fuzdev/tsv`, and `tsv strip` in both CLIs, turn TypeScript into JS by blanking every type
  to whitespace, so every line and column stays where it was. TypeScript that blanking cannot
  erase (`enum`, a value `namespace`, parameter properties, `import =`, `export =`, `<T>x` —
  what `erasableSyntaxOnly` rejects — and an `as` / `satisfies` whose blanking would regroup
  its expression) is refused rather than transformed, returned as an error, not thrown. Like
  `format`, an unnamed goal reads a module first and retries as a script, and a `.mts` path is
  always a module; `tsv strip` takes `.ts`/`.mts`/`.cts` paths (exit 0 stripped, 1 refused,
  2 an error). The format-only and parse-only packages do not carry it. See `docs/strip.md`
- feat: a `TSMethodSignature` carries `readonly: true` when written (tsc's parser accepts it;
  acorn-typescript rejects it)
- **breaking** fix: code that parsed at 0.6.0 and now rejects, as tsc or Svelte does — a bare
  type assertion as an assignment target (`a as T = 1`, `<T>a += 1`; parenthesized it still
  parses), and a hashbang at the start of a Svelte `<script>` or template expression
- fix: a type argument list followed by `<`, or by `+`/`-` on the next line, parses as tsc
  reads it (`f<T><U>(x)` is a comparison)
- fix: a prefix operator over a postfix update no longer continues into a call on the next
  line (`a = !b++` then `(z) => z` is two statements)

## 0.6.0

- **breaking** feat: parsing returns the span-only AST by default — `start`/`end` on every
  node, no `loc` and no Svelte `name_loc` — in every package and both CLIs, like acorn's
  `locations: false`. Pass `{locations: true}` (or `tsv parse --locations`) for `loc`, now
  computed in JS from the offsets and the source and appended last on each object (the native
  CLI places it after `end`, so a re-serialized tree no longer byte-matches its output);
  `--no-locations` is gone
- **breaking** feat: `loc` has one definition — the line and UTF-16 column of each object's own
  `start`/`end`, counting ECMAScript line terminators in TypeScript (acorn's
  `locations: true` exactly) and `\n` alone in Svelte and CSS. Every object with `start`/`end`
  gets one (Svelte template nodes, `Root`, `<style>`, comments and CSS nodes included), and
  Svelte's `loc` quirks are not reproduced: a `<script>`'s `Program.loc` follows its
  `start`/`end` rather than the tag, and a destructured block binding, a block binding's `: T`
  and a lone CR/LS/PS no longer shift a position. A Svelte source holding a lone CR/LS/PS no
  longer throws
- **breaking** feat: `tsv_ast.d.ts` declares `loc` and `name_loc` optional, as estree does; the
  `{locations: false}` overloads returning `any` are gone, so every parse returns its typed
  root. `parse_*_json` takes only `sourceType` (its string is the span-only wire)
- **breaking** feat: `create_locator(source, {language})` requires the language and no longer
  takes `{ast}`; the bare `loc_of` export is gone (use a locator's); `reconstruct_locations`
  reads the language off a parse's root — a `Root`, a `StyleSheetFile`, or a `Program` spanning
  the source — and throws on anything else passed without `{language}`
- **breaking** feat: the `Loc` type is gone for `SourceLocation` (with `Position`, the AST types'
  own, at the package root); `LocationOptions` is `ReconstructLocationsOptions`, and
  `create_locator` takes `LocatorOptions`
- **breaking** feat: a parse or format of a source that does not parse throws a `SyntaxError`
  (typed `TsvSyntaxError`) with `start` — the UTF-16 offset, in the AST's coordinates — and
  `loc: {line, column}`; the message's `line:col` header follows the same definition, its
  excerpt drops a leading BOM, and a format error is located in the caller's own source, CRLF
  included
- **breaking** feat: every argument error is a `TypeError`, with one message in every package —
  a source that is not a string or not well-formed UTF-16 (the WASM packages read a non-string
  as the empty document outside Node, and a lone surrogate became U+FFFD), a bad options bag, an
  unknown key, a wrong-typed value — and the locations helpers refuse the same way
- **breaking** feat: for Rust consumers of the language crates, `convert_ast_json_bytes` /
  `convert_ast_json_string` write the span-only wire; the loc wire is
  `convert_ast_json_bytes_with_locations`, behind a new `locations` cargo feature, and the
  `_no_locations` functions are gone
- feat: a locator's `position_at(offset)` gives one offset's `{line, column}`; `position_at` and
  `loc_of` throw a `RangeError` for an offset the source doesn't hold
- feat: a `./locations` subpath export on the parse-capable packages — the line/column helpers
  alone, loading no engine
- fix: format refuses a Svelte document with a lone CR inside an in-tag `//` comment, where
  folding the CR to a line feed ended the comment early and turned the rest of its line into
  markup
- fix: in a Svelte template expression, comments around a JSDoc cast's parens or a grouping
  paren pair attach as Svelte's parser attaches them — a comment Svelte gives the discarded
  paren, the cast's own `@type` comment included, is no longer attached to the inner expression;
  a `{#snippet}` parameter's JSDoc cast keeps its `ParenthesizedExpression`, as Svelte's does
- fix: a Svelte multi-line block comment's `value` is dedented by its own line in the document,
  not by the text Svelte's reader handed acorn, so it can differ from Svelte's where a
  `<script>` prefix, block binding or `{#snippet}` head shares that line

## 0.5.0

- **breaking** fix: the no-locations helper's Svelte `loc_of` (bare, or a `create_locator`'s) now
  requires the span-only tree as `{ast}` and throws without it
- fix: various formatting and parsing fixes
- perf: misc parsing and formatting improvements

## 0.4.1

- fix: various formatting and parsing fixes
- chore: track Svelte 5.57.0

## 0.4.0

- **breaking** chore: the three WASM packages are renamed to kebab-case — `@fuzdev/tsv_wasm` →
  `@fuzdev/tsv-wasm`, `@fuzdev/tsv_format_wasm` → `@fuzdev/tsv-format-wasm`,
  `@fuzdev/tsv_parse_wasm` → `@fuzdev/tsv-parse-wasm` — matching the `@fuzdev/tsv-<triple>` platform
  packages, the `tsv-<triple>` release assets and the `tsv-format` VS Code extension, so tsv's whole
  npm surface spells one way; the snake_case names stop at 0.3.x and are deprecated on npm with a
  pointer to their replacement. Exports, options and the `tsv` bin are unchanged; the Rust crates
  keep their `tsv_*` names
- feat: a `darwin-x64` platform package joins the native set, so `@fuzdev/tsv` installs on Intel
  Macs and under x64 Node on Apple Silicon instead of throwing at import; its `tsv` CLI binary is
  attached to the GitHub Release like the others
  ([#1040](https://github.com/fuzdev/tsv/pull/1040))
- fix: a relational chain such as `x < y > z` no longer prints in a form that re-parses as a
  type-argument instantiation when a line break lands after the `>` — tsv keeps a paren pair around
  the `<` operand, so the output reads back as the comparison the author wrote
  ([#1039](https://github.com/fuzdev/tsv/pull/1039))
- fix: restore the CSS parse speed lost in 0.3.0 — a declaration value is ruled out for operator
  splitting before its run is tokenized ([#1037](https://github.com/fuzdev/tsv/pull/1037))

## 0.3.0

- **breaking** feat: native binaries, both CLI and JS lib — install `@fuzdev/tsv` (N-API addon plus
  the real native `tsv` CLI; `npx tsv` execs the binary) over `@fuzdev/tsv-<triple>` platform
  packages for Linux (x64 gnu and musl, arm64 gnu), macOS arm64, and Windows x64; API-compatible
  with `@fuzdev/tsv-wasm` (minus the WASM-only `init`/`init_sync`/`wasm_module`/`reinstantiate` and
  `IgnoreStack`'s `free()`), which stays the universal fallback. The same CLI binaries are attached
  to each GitHub Release with a `SHA256SUMS`, every asset carrying a Sigstore build provenance
  attestation, for use without npm
  ([#717](https://github.com/fuzdev/tsv/pull/717), [#718](https://github.com/fuzdev/tsv/pull/718),
  [#720](https://github.com/fuzdev/tsv/pull/720), [#725](https://github.com/fuzdev/tsv/pull/725),
  [#726](https://github.com/fuzdev/tsv/pull/726), [#1035](https://github.com/fuzdev/tsv/pull/1035))
- **breaking** chore: every package now requires Node >=22 (was >=20)
  ([#725](https://github.com/fuzdev/tsv/pull/725))
- **breaking** feat: every parse/format export takes an optional acorn-style options object —
  `parse_*(source, {locations?, sourceType?})` and `format_*(source, {sourceType?})`, replacing the
  flat `*_no_locations` / `*_with_goal` names; unknown keys throw, `sourceType` is TypeScript-only,
  and `ParseOptions`/`FormatOptions` (plus their `TypeScript*` variants) are exported types. The CLI
  flag is `--source-type` (was `--goal`), and naming one for a Svelte or CSS input is an error rather
  than ignored ([#645](https://github.com/fuzdev/tsv/pull/645),
  [#713](https://github.com/fuzdev/tsv/pull/713))
- **breaking** feat: the exported `IgnoreStack` splits `push_tsv` into `push_formatignore` /
  `push_prettierignore`, `heuristic_shadow_warning` becomes `shadow_warning` (returning `undefined`
  when there's nothing to warn), and it gains the per-path queries the CLIs use —
  `path_shadow_warning`, `unsupported_extension_error`, `excluded_argument_warning`,
  `gitignore_symlink_warning`, `unresolvable_root_error` — so an embedder reproduces exactly what
  `tsv format` would touch
- **breaking** feat: strictness follows the spec — `sourceType: 'script'` parses a sloppy script
  (strict only under its own `"use strict"` prologue, so `with` and legacy octal literals and
  escapes parse there), a module is always strict (legacy string escapes now reject in one), and
  `format` with no `sourceType` parses as a module and retries as a script only if that fails, so
  legacy scripts format from a bare `tsv format` (`.mjs`/`.mts` excepted); `with` is a reserved word
  in every mode, so it no longer parses as a name
- **breaking** fix: the parsers reject what their oracles reject — TypeScript: a raw newline inside
  a string literal, the `[no LineTerminator here]` positions, `for await` without `of`, a definite
  `!` on a `for` header's declaration, `typeof 5`, a compound operator inside a destructuring or
  `for` target (`[a += b] = xs`, which used to parse and drop the operator); Svelte: a duplicate
  `{:else}`, a block tag in attribute position, an unterminated quoted attribute (each of which used
  to parse and corrupt the document), an unknown `<svelte:*>` name, a nested `<svelte:options>` —
  and accept what they accept: strict-mode-reserved words as binding names (`let`, `yield`,
  `implements`), `let` as a reference in `for` heads, type-asserted `for-in`/`of` targets
  (`for (a! of xs)`), decorator type arguments, ambient generator/async declarations,
  `declare module 'x'` with no `;`, and the tsc corpus's remaining over-rejections
  ([#618](https://github.com/fuzdev/tsv/pull/618), [#619](https://github.com/fuzdev/tsv/pull/619),
  [#621](https://github.com/fuzdev/tsv/pull/621), [#628](https://github.com/fuzdev/tsv/pull/628),
  [#629](https://github.com/fuzdev/tsv/pull/629), [#630](https://github.com/fuzdev/tsv/pull/630),
  [#638](https://github.com/fuzdev/tsv/pull/638), [#640](https://github.com/fuzdev/tsv/pull/640),
  [#673](https://github.com/fuzdev/tsv/pull/673), [#705](https://github.com/fuzdev/tsv/pull/705),
  [#708](https://github.com/fuzdev/tsv/pull/708), [#710](https://github.com/fuzdev/tsv/pull/710),
  [#711](https://github.com/fuzdev/tsv/pull/711), [#736](https://github.com/fuzdev/tsv/pull/736),
  [#737](https://github.com/fuzdev/tsv/pull/737), [#776](https://github.com/fuzdev/tsv/pull/776),
  [#778](https://github.com/fuzdev/tsv/pull/778), [#812](https://github.com/fuzdev/tsv/pull/812),
  [#814](https://github.com/fuzdev/tsv/pull/814), [#872](https://github.com/fuzdev/tsv/pull/872),
  [#877](https://github.com/fuzdev/tsv/pull/877), [#878](https://github.com/fuzdev/tsv/pull/878),
  [#881](https://github.com/fuzdev/tsv/pull/881), [#893](https://github.com/fuzdev/tsv/pull/893),
  [#894](https://github.com/fuzdev/tsv/pull/894), [#895](https://github.com/fuzdev/tsv/pull/895),
  [#912](https://github.com/fuzdev/tsv/pull/912), [#915](https://github.com/fuzdev/tsv/pull/915))
- **breaking** fix: parse output tracks its canonical oracles — CSS roots gain `comments:
  CSSComment[]` and `::part()`/`::slotted()` gain an `args: SelectorList`
  ([#766](https://github.com/fuzdev/tsv/pull/766)), Svelte components without `lang="ts"` emit
  vanilla acorn's wire shape in every expression island, not just `<script>` —
  `ImportExpression.options` instead of `arguments`, get/set `Property` key order
  ([#774](https://github.com/fuzdev/tsv/pull/774)) — comment attachment reaches every island node
  ([#891](https://github.com/fuzdev/tsv/pull/891), [#896](https://github.com/fuzdev/tsv/pull/896)),
  acorn-typescript alignments through 1.0.13 ([#702](https://github.com/fuzdev/tsv/pull/702),
  [#764](https://github.com/fuzdev/tsv/pull/764)), span, loc and key-order alignments
  ([#583](https://github.com/fuzdev/tsv/pull/583), [#625](https://github.com/fuzdev/tsv/pull/625),
  [#882](https://github.com/fuzdev/tsv/pull/882), [#885](https://github.com/fuzdev/tsv/pull/885),
  [#888](https://github.com/fuzdev/tsv/pull/888), [#889](https://github.com/fuzdev/tsv/pull/889),
  [#919](https://github.com/fuzdev/tsv/pull/919)), Svelte and CSS offsets counted past a leading
  BOM as their parsers strip it (TypeScript keeps file coordinates, as acorn does), a template
  element's `raw`/`cooked` folding a literal `<CR><LF>` to `<LF>` per the spec
  ([#727](https://github.com/fuzdev/tsv/pull/727)), JS-exact numeric literal values
  ([#553](https://github.com/fuzdev/tsv/pull/553)), and corrected legacy-octal-escape and HTML
  character-reference decoding ([#633](https://github.com/fuzdev/tsv/pull/633),
  [#635](https://github.com/fuzdev/tsv/pull/635))
- fix: the bundled `tsv_ast.d.ts` now types the whole wire outside the CSS subtree and is gated
  against the fixture corpus — `Script.content` is a `Program` (was `unknown`),
  `Program.sourceType` is `'script' | 'module'`, `LogicalExpression`, `WithStatement` and the
  Svelte-built node shapes are declared, acorn nodes inside a Svelte component carry
  `leadingComments`/`trailingComments`, and the never-emitted `TSInterfaceHeritage` and
  `TSMappedTypeParameter` are gone
  ([#890](https://github.com/fuzdev/tsv/pull/890))
- **breaking** fix: a path named on the command line is bounded by the ignore files like a walked
  one — a file or directory a `.gitignore` rule excludes is skipped with a warning that gives the
  re-include lines, one a `.formatignore`/`.prettierignore` rule excludes is skipped quietly (as
  prettier does), and a run whose every argument was an excluded file exits 0; a symlinked argument
  is graded as the link git sees, not its target. Naming a file tsv doesn't format
  (`tsv format some.json`) is now an upfront argument error instead of being parsed as TypeScript
  ([#709](https://github.com/fuzdev/tsv/pull/709))
- **breaking** feat: `format-ignore` / `prettier-ignore` are honored in many more positions (type
  members, parameters, arguments, declarators, statement and declaration heads, Svelte braced
  heads), and only an own-line directive acts — one sharing its line with code is an ordinary
  comment ([#572](https://github.com/fuzdev/tsv/pull/572),
  [#913](https://github.com/fuzdev/tsv/pull/913)); a frozen statement keeps its ASI semicolon and
  required parens so the output reparses
  ([#897](https://github.com/fuzdev/tsv/pull/897)), and a `-start`/`-end` range no longer prints a
  `<script>`/`<style>` inside it twice ([#610](https://github.com/fuzdev/tsv/pull/610))
- feat: more formatting that takes advantage of Svelte 5 whitespace changes
  ([#558](https://github.com/fuzdev/tsv/pull/558), [#563](https://github.com/fuzdev/tsv/pull/563),
  [#600](https://github.com/fuzdev/tsv/pull/600), [#601](https://github.com/fuzdev/tsv/pull/601),
  [#606](https://github.com/fuzdev/tsv/pull/606), [#607](https://github.com/fuzdev/tsv/pull/607),
  [#609](https://github.com/fuzdev/tsv/pull/609), [#750](https://github.com/fuzdev/tsv/pull/750),
  [#768](https://github.com/fuzdev/tsv/pull/768), [#905](https://github.com/fuzdev/tsv/pull/905),
  [#906](https://github.com/fuzdev/tsv/pull/906), [#907](https://github.com/fuzdev/tsv/pull/907),
  [#908](https://github.com/fuzdev/tsv/pull/908), [#909](https://github.com/fuzdev/tsv/pull/909),
  [#910](https://github.com/fuzdev/tsv/pull/910), [#911](https://github.com/fuzdev/tsv/pull/911),
  [#918](https://github.com/fuzdev/tsv/pull/918), [#1006](https://github.com/fuzdev/tsv/pull/1006))
- fix: many formatting fixes
- fix: no comment is dropped or double-printed, and a `//` no longer swallows the code after it
  into an output that doesn't reparse; an embedded body in a language tsv doesn't format
  (`<script lang="coffee">`, `<template lang="pug">`, `type="application/json"`) is copied verbatim
  instead of being parsed or re-indented ([#875](https://github.com/fuzdev/tsv/pull/875),
  [#879](https://github.com/fuzdev/tsv/pull/879))
- feat: the JS CLIs format directories in parallel on `node:worker_threads` — `--jobs` is no longer
  ignored. The Node entry exports `wasm_module` and the `./worker` subpath initializes a worker from
  it without recompiling. On every CLI, an explicit `--jobs` past `4 × logical CPUs` clamps with a
  warning and a thread the OS refuses narrows the pool instead of failing the run
  ([#873](https://github.com/fuzdev/tsv/pull/873), [#883](https://github.com/fuzdev/tsv/pull/883),
  [#884](https://github.com/fuzdev/tsv/pull/884))
- fix: both CLIs survive a closed or non-blocking pipe (`tsv format . | head` no longer aborts or
  loses its report of what changed), and the JS CLI refuses to rewrite a file whose bytes aren't
  valid UTF-8 rather than writing U+FFFD back over it
- fix: a panic no longer breaks the engine — the WASM instance stays callable after a trap
  ([#616](https://github.com/fuzdev/tsv/pull/616)) and the native addon throws a JS error instead of
  aborting the host ([#717](https://github.com/fuzdev/tsv/pull/717)); the one trap that does poison
  a WASM instance, a stack overflow (~2,500 nesting levels), is recoverable through the new
  `reinstantiate()` export (objects from the old instance are invalidated; `free()` on one is a safe
  no-op), which the `tsv` bin calls automatically ([#886](https://github.com/fuzdev/tsv/pull/886));
  every native `tsv` CLI route and thread runs on one stated 32 MiB stack
  ([#874](https://github.com/fuzdev/tsv/pull/874))
- fix: every `<CR>`/`<CR><LF>` in formatted output folds to `<LF>`, verbatim-copied regions included
  ([#880](https://github.com/fuzdev/tsv/pull/880)); `tsv parse --pretty` no longer fails on deeply
  nested input ([#1001](https://github.com/fuzdev/tsv/pull/1001)); the CSS printer keeps a comma
  closing a declaration value (`transition: a,`) rather than dropping it
  ([#615](https://github.com/fuzdev/tsv/pull/615))
- feat: `tsv --version` ([#726](https://github.com/fuzdev/tsv/pull/726)); the `locations` helper
  rebuilds Svelte `name_loc` ([#582](https://github.com/fuzdev/tsv/pull/582)) and throws, rather
  than guessing, on the two Svelte shapes the span-only wire can't disambiguate
  ([#885](https://github.com/fuzdev/tsv/pull/885)); `.d.ts` relative specifiers carry `.js`, so the
  packages type under `moduleResolution: node16`/`nodenext`
  ([#873](https://github.com/fuzdev/tsv/pull/873))

## 0.2.0

Formatting is now non-configurable by design -
tsv has no config that changes its formatting style behavior, and none will be added.
(this has no observable API changes because options had been deferred)

- feat: adopt Svelte's Prettier settings,
  `bracketSpacing: true` and `trailingComma: 'none'`
  [#78](https://github.com/fuzdev/tsv/pull/78)
- feat: collapse render-insignificant spaces and
  converge on block style wrapping using Svelte 5 whitespace changes
  ([#76](https://github.com/fuzdev/tsv/pull/76), [#447](https://github.com/fuzdev/tsv/pull/447),
  [#449](https://github.com/fuzdev/tsv/pull/449), [#515](https://github.com/fuzdev/tsv/pull/515))
- feat: `tsv format` directory discovery now honors `.gitignore` and the tsv-native
  `.formatignore` hierarchically (one per directory, repo-rooted like git —
  unlike Prettier, which reads only one `.gitignore` and one `.prettierignore`
  relative to the cwd), plus a repo-root `.prettierignore` for drop-in compat
  ([#50](https://github.com/fuzdev/tsv/pull/50))
- feat: `tsv format --list` prints the in-scope files without formatting
- feat: support `format-ignore` as an alias to `prettier-ignore`
  (along with `format-ignore-start` and `format-ignore-end` for templates)
  ([#41](https://github.com/fuzdev/tsv/pull/41))
- fix: various conformance fixes to the formatter and parser
- feat: uniform indentation on continuations
  ([#27](https://github.com/fuzdev/tsv/pull/27), [#33](https://github.com/fuzdev/tsv/pull/33))
- fix: expressions in Svelte block tags now consistently use TS printing paths,
  fixing oversights prettier-plugin-svelte
- test: add seeded mutational fuzzer
- perf: avoid Token copying in lexer [#191](https://github.com/fuzdev/tsv/pull/191)
- perf: reduce heap allocations across the lexer, parser and printers (~47 PRs, #17–#542)

## 0.1.0

- init
- add `@fuzdev/tsv-wasm` — the full tool (format + parse) in one package, with a
  `tsv` bin (`format` + `parse` subcommands mirroring the native CLI's flags and
  exit codes; single-threaded WASM — `--jobs` is accepted and ignored)
- slim `@fuzdev/tsv-parse-wasm` to parse-only (the `format_*` exports and their
  printers move to `@fuzdev/tsv-wasm`; wasm drops from ~2.9 MB to ~1.7 MB raw,
  ~895 KB to ~515 KB gzipped)
