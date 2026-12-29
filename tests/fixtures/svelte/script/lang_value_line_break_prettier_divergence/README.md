# lang_value_line_break_prettier_divergence

`<script lang=ts` with a line break behind the bare value.

Svelte finds a document's language with a regex over its raw text, and a bare value there runs on
past a line break: it reads `ts⏎`, which is not `ts`, so the document is JavaScript and
`fn(a < b, c > (a, b))` passes two comparisons. Prettier prints `lang="ts"`, which makes the
document TypeScript and the same text the generic call `a<b, c>(a, b)`. tsv keeps the tag as written.

See [conformance_prettier_svelte.md §Svelte: the spelling that decides the document's language](../../../../../docs/conformance_prettier_svelte.md#svelte-the-spelling-that-decides-the-documents-language).
