# tsv_html

> HTML spec data and the answers the HTML spec gives — a pure function over text, no AST.

The published home of what tsv reads from the HTML spec: the named character references
table. The long-term target is a spec-faithful HTML library, so the public surface holds only
spec data and spec answers — an item whose answer is a tool's reading of the spec, however
close, does not belong here. The answers Svelte's compiler and prettier-plugin-svelte give
(block / void / foreign classification, the whitespace sets, Svelte's auto-close table and
tag-name tail class, Svelte's character-reference decoder) are tool answers, not the spec's,
and live privately in `tsv_svelte` (`src/html/`). A spec-faithful optional-tags table or
custom-element name check would be a new item here, and Svelte's own would stay in
`tsv_svelte`. See the root [CLAUDE.md §Language-Level concerns (classification)](../../CLAUDE.md#language-level-concerns-classification).

- **Changing the public API**: read `src/lib.rs`, whose crate docs state what may change in
  which release, and `src/entities.rs`.
- **Changing the entity table, its hash or its generator**: read `src/entities_gen.rs`, and
  `entity` in `src/entities.rs`.
- **Changing the license, or what a package ships of this crate**: read `NOTICE` and the
  comments in `Cargo.toml`.

Zero dependencies: no `tsv_*` crate, no external crate, no build script (`serde_json`
is a dev-dependency, for the entity-table generator alone).
Current consumer: `tsv_svelte` — its private character-reference decoder (the
named-reference match).

## Distinctives

- **Text in, the table's own strings out.** The lookup takes text, not AST nodes or a parser's
  name representation, and answers `'static` strings, so the crate stays independent of any
  particular parser. What a caller does with a match — the attribute-value rule for a legacy
  name, the parse errors — is the caller's (`tsv_svelte`'s decoder applies Svelte's).
- **Committed entity table**: `src/entities_table.rs` is generated from
  `src/entities.json` (the WHATWG HTML
  [named character references list](https://html.spec.whatwg.org/entities.json),
  name → the characters it stands for) by `npm run entities:update`; never edit it by hand. No
  script fetches the JSON: to refresh it, reduce WHATWG's file to this shape (drop each name's
  `&`, keep only its `characters`), then run the update. The generator is the
  `entities_table_is_fresh` unit test (`src/entities_gen.rs`), which fails when the committed
  file is stale, so `npm run test` gates it.
- **No build script, and no code generator, JSON parser or `phf` in a consumer's build.** The
  table is addressed as a `phf` map is, but is not a `phf::Map`: a consumer can turn on `phf`'s
  `ptrhash` feature, which changes that type, and a committed `phf::Map` literal would then
  stop compiling.
- **The table holds no pointers.** Every name and its characters sit end to end in one string,
  and a slot's row is a byte offset and two lengths: a `&str` in a static is a relocation the
  loader applies at every start of a position-independent binary. The generator fails on a
  value its column cannot hold.
- **Every legacy (semicolon-less) name has a twin with its `;`**, a table fact a unit test pins
  and the decoder's `;` handling rests on.
- **The license is the crate's own.** The list is WHATWG's
  under CC BY 4.0 (BSD 3-Clause where incorporated into source code). The crate ships
  only the generated table, so its license is `0BSD AND BSD-3-Clause` (its own, not the
  workspace's; every npm package states the same, `NPM_SHARED_METADATA`); `NOTICE`
  carries the attribution and both licenses, and ships in the crate — and, since
  BSD 3-Clause asks a binary distribution to carry it, in every npm package and
  every GitHub Release beside the CLI binaries (`THIRD_PARTY_NOTICE` in
  `scripts/npm_metadata.ts` names it; the staging scripts copy it verbatim and
  `validate:artifacts` and the package suites fail a package without it). `tsv_svelte`
  carries none of the table (it calls `match_named_character_reference`), so its license stays the
  workspace's 0BSD.
