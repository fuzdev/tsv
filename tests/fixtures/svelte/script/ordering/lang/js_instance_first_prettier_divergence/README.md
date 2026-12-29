# js_instance_first_prettier_divergence

The reverse of [ts_instance_first](../ts_instance_first_prettier_divergence/): the first
`<script … lang=…>` is the instance script's `lang="js"`, so Svelte reads the component as
JavaScript, and in the canonical order the module script's `lang="ts"` would make it TypeScript.
Svelte accepts both orders, but not as the same program: `{a < b > (c)}` is two comparisons in
JavaScript and a generic call in TypeScript.

tsv: the instance script stays above the module script; `<svelte:options>` still prints first
Prettier: prints the module script first, which changes the component's language, and holds that
form (`output_prettier.svelte`)

## Reason

◆prettier_bug. See
[conformance_prettier_svelte.md §Svelte: Root section ordering](../../../../../../../docs/conformance_prettier_svelte.md#svelte-root-section-ordering).
