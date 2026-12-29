# script_text_first_prettier_divergence

Svelte looks for the first `<script … lang=…>` in the raw source, before it parses anything, so
the text of a string counts. Here the instance script has no `lang` of its own, and the string in
its body makes the component TypeScript; in the canonical order the module script's `lang="js"`
would come first and make it JavaScript.

tsv: the instance script stays above the module script; the template still prints below both
Prettier: prints the module script first, which changes the component's language, and holds that
form (`output_prettier.svelte`)

## Reason

◆prettier_bug. See
[conformance_prettier_svelte.md §Svelte: Root section ordering](../../../../../../../docs/conformance_prettier_svelte.md#svelte-root-section-ordering).
