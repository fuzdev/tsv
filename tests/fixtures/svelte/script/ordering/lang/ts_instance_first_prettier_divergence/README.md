# ts_instance_first_prettier_divergence

Svelte reads a component's language off the source text: the first `<script … lang=…>` decides
for every script and every `{…}`. Here that is the instance script's `lang="ts"`, written above
a `<script module lang="js">`. In the canonical order the module script would come first and make
the component JavaScript, which has no `let a: number` and no `{a as number}`.

tsv: the instance script stays above the module script, each with its comment; the template and
the `<style>` still take their canonical places
Prettier: prints the module script first, and Svelte refuses the output, prettier's own second
pass included (`output_prettier.svelte`)

## Files

- `unformatted_ours_style_first.svelte` — the `<style>` and the template written above both
  scripts: the sections that don't decide the language are sorted.
- `unformatted_ours_mid_template.svelte` — both scripts written between template nodes.

## Reason

◆prettier_bug ◆parser_compat. See
[conformance_prettier_svelte.md §Svelte: Root section ordering](../../../../../../../docs/conformance_prettier_svelte.md#svelte-root-section-ordering).
