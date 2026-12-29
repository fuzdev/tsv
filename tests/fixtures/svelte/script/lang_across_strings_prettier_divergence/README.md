# lang_across_strings_prettier_divergence

A `<script lang=…>` put together from two strings, in a document whose own `<script>` names no
language.

Svelte finds a document's language with a regex over its raw text, which reads on from the
`<script ` of one string to the next `>`, whatever stands between. In `' lang=\'ts\'>'` the value it
finds is a backslash, so the document is JavaScript. Prettier swaps that string's quotes to save the
escapes, which leaves `lang='ts'` and makes the document TypeScript. tsv keeps the quotes, though the
string itself holds no `<script`.

See [conformance_prettier_svelte.md §Svelte: the spelling that decides the document's language](../../../../../docs/conformance_prettier_svelte.md#svelte-the-spelling-that-decides-the-documents-language).
