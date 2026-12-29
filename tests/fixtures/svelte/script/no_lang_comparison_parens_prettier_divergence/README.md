# no_lang_comparison_parens_prettier_divergence

The comparisons of [no_lang_comparison](../no_lang_comparison_prettier_divergence/) with a pair
around the last operand that nothing needs: `fn(a < b, c > (d))`.

In JavaScript the pair is redundant, so tsv drops it as it does behind any operator, and the
result is one prettier keeps too. From the authored pair prettier reads a generic call and prints
`fn(a<b, c>(d))` instead (`prettier_variant_type_arguments`), which tsv reads back as the two
comparisons it still is to Svelte.

See [conformance_prettier_svelte.md §Svelte: comparisons in a `<script>` with no `lang="ts"`](../../../../../docs/conformance_prettier_svelte.md#svelte-comparisons-in-a-script-with-no-langts).
