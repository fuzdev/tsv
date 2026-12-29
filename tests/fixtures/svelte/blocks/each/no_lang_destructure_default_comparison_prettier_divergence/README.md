# no_lang_destructure_default_comparison_prettier_divergence

An array literal as a destructuring default in a block pattern, in a document with no `lang="ts"`: its comparisons print by the rules any list's do, with no pair kept or added.

tsv: `{#each rows as { cells = [a < b, c > (d, e)] }}`
Prettier: throws `unknown node type: BinaryExpression`

## Reason

JavaScript has no type arguments, so `[a < b, c > (d, e)]` is two comparisons to every reader of the document, with the author's pairs or without them. A pair the author wrote around one strips, none is added ahead of an arrow function's block body, and a number that heads a chain takes its usual pair behind a `>`. In a TypeScript document each of those would tell the list from a generic call ([destructure_default_relational_region](../destructure_default_relational_region_prettier_divergence/)).

prettier-plugin-svelte's block-pattern printer has no arm for a `BinaryExpression` and throws, so no format oracle exists. `prettier_rejects.txt` pins the error.

## Variants

`unformatted_ours_pairs` is the same document with the author's pair around each comparison.

See [conformance_prettier_svelte.md §Svelte: operator in a block-pattern array default](../../../../../../docs/conformance_prettier_svelte.md#svelte-operator-in-a-block-pattern-array-default) and [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens).
