# TypeScript in a component with no `lang="ts"` — a tracked over-acceptance

A component whose only `<script>` carries **no** `lang` attribute, using TypeScript syntax
in every island: type annotations in the script itself (`let x: number`), a generic and
typed snippet head (`{#snippet fn<T>(a: T)}`), a typed `{#each}` binding
(`as item: string`), a type assertion in an `{#await}` head (`p as Promise<string>`),
`satisfies` / `as` casts in expression tags, and a division after a postfix `!` (`{x! / 2}`).

## What each side does

- **Svelte** decides TypeScript **once per document** — the first `<script>` that names a
  `lang` sets `parser.ts`, and only where that value is `ts` — and every reader keys on
  that flag: a plain `<script>` is handed to vanilla
  acorn (which rejects `x: number`), the snippet reader matches `<` only when `parser.ts`,
  the block readers hand a typed binding — and an `{#await}` head — to plain acorn, and the
  expression readers reject `as` / `satisfies`. So Svelte **rejects** this input at the
  first island it reaches (`Unexpected token` on the script). `expected_svelte.json` holds
  the parse-failure marker.
- **prettier** (via prettier-plugin-svelte) inherits that verdict and throws — no format
  oracle exists, which is what `prettier_rejects.txt` pins (`Expected token (`, the plugin
  reaching the snippet head first).
- **tsv** reads the same flag, and reads the document as JavaScript wherever the two grammars
  would read one text apart. It doesn't refuse TypeScript that is no JavaScript at all, so it
  **accepts** — `expected_ours.json` — and formats it as a fixed point.

## Why this fixture exists

This is **not** a sanctioned correction: Svelte's verdict is the drop-in target, and a
document with no `ts` flag is JS. tsv's grammar refuses only what the flag decides the reading
of so far, which makes this **one class across
every TS-bearing island**, not a snippet bug — the parser-level twin of the over-acceptance
`tsv_svelte_compile` refuses at the compile level. The fixture is the **ledger entry**: it
pins the over-acceptance so it is visible and reviewable, and it fails the day the parser
refuses TypeScript in full (Svelte's rejection then matches tsv's, and the fixture converts
to `input_invalid_*` cases, as the type-argument lists already have in
[expressions/no_lang_comparison](../../expressions/no_lang_comparison/)). Until then, a plain-`<script>` component's TypeScript is
accepted-and-formatted rather than refused. Nothing here has a JavaScript reading, so the
reprint is of the only program the text can be.

See [conformance_svelte_ts.md §TypeScript-mode gating](../../../../../docs/conformance_svelte_ts.md#typescript-mode-gating-tracked-over-acceptance)
and [conformance_prettier_svelte.md §Svelte: prettier inherits Svelte's parse verdict](../../../../../docs/conformance_prettier_svelte.md#svelte-prettier-inherits-sveltes-parse-verdict).
