# lang_in_string_prettier_divergence

A `<script lang=…>` in a string, in a document whose own `<script>` names no language.

Svelte finds a document's language with a regex over its raw text, the string's included. In
`'<script lang=\'ts\'>'` the value it finds is a backslash, so the document is JavaScript. Prettier
swaps the string's quotes to save the escapes, which leaves `lang='ts'` and makes the document
TypeScript. tsv keeps the quotes of every string in the document, since the match can span several
([lang_across_strings](../lang_across_strings_prettier_divergence/)).

See [conformance_prettier_svelte.md §Svelte: the spelling that decides the document's language](../../../../../docs/conformance_prettier_svelte.md#svelte-the-spelling-that-decides-the-documents-language).
