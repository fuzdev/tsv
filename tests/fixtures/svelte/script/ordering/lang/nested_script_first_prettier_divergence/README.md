# nested_script_first_prettier_divergence

The first `<script … lang=…>` in the source need not be a top-level one: here it is a
`lang="ts"` script inside `<svelte:head>`, written above an instance script with `lang="js"`. Svelte
reads the component as TypeScript, and in the canonical order, with the instance script above the
template, it would be JavaScript.

tsv: the template stays above the instance script; the `<style>` still prints last
Prettier: prints the instance script first, and Svelte refuses the output, prettier's own second
pass included (`output_prettier.svelte`)

## Files

- `unformatted_ours_style_first.svelte` — the `<style>` written above the template.
- `unformatted_ours_mid_template.svelte` — the instance script written between two template
  nodes. The template prints whole, so the script goes below all of it.

## Reason

◆prettier_bug ◆parser_compat. See
[conformance_prettier_svelte.md §Svelte: Root section ordering](../../../../../../../docs/conformance_prettier_svelte.md#svelte-root-section-ordering).
