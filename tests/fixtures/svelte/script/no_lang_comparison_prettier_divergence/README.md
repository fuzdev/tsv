# no_lang_comparison_prettier_divergence

Two comparisons in one list, `a < b` and `c > (d, e)`, in a plain `<script>`.

Svelte reads a document whose `<script>` names no `lang="ts"` as JavaScript, where a `<` is always
the operator: `fn(a < b, c > (d, e))` passes two arguments. tsv prints it that way.

Prettier reads every `<script>` as TypeScript, whatever its `lang`, takes `<b, c>` for a
type-argument list and prints `fn(a<b, c>(d, e))`. Svelte still reads two comparisons there, or
refuses the output where the list holds a type JavaScript can't read (`fn(a<(b) => c, d>(e, f))`),
and `fn(a < (b | c), …)` loses a pair that decides what is compared.

In the template prettier reads JavaScript too, and the two agree:
[expressions/no_lang_comparison](../../expressions/no_lang_comparison/).

See [conformance_prettier_svelte.md §Svelte: comparisons in a `<script>` with no `lang="ts"`](../../../../../docs/conformance_prettier_svelte.md#svelte-comparisons-in-a-script-with-no-langts).
