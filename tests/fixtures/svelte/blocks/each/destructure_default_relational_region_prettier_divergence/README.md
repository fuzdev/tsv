# destructure_default_relational_region_prettier_divergence

An array literal as a destructuring default in a block pattern (`{#each rows as { cells = [(a < b), c > (d, e)] }}`) is a comma list, so the pairs between an element holding a `<` and a later one holding a `>` that may close it as type arguments print as the author wrote them.

tsv: `{#each rows as { cells = [(a < b), c > (d, e)] }}`
Prettier: throws `unknown node type: BinaryExpression`

## Reason

**Semantic preservation.** Under `<script lang="ts">` Svelte reads the pattern with acorn-typescript, which, like tsc, reads past a `<` as a type-argument list wherever it can complete one. With the author's pair stripped, `[a < b, c > (d, e)]` holds one generic call where the author wrote two comparisons. So does the list with a pair the printer would add (`v => v` as `(v) => v`, a function type) or strip (`typeof (c)` as `typeof c`, a type query).

A block pattern's own delimiters are the Svelte printer's, which builds each element on its own. A list these rules cover is printed whole by the TypeScript printer instead, as it is in a `<script>`, one element to a line where it breaks. That holds for a list whose `>` closes nothing (`[a < b, () => { … }, c > d]`) too.

One pair is added that the author may not have written: around a comparison ahead of an arrow function's block body (`[a < b, () => { return x, y; }, c > (d, e)]`), which the type grammar reads as a type literal ([relational_sibling_arrow_body_pair](../../../../typescript/expressions/binary/relational_sibling_arrow_body_pair_prettier_divergence/)).

prettier-plugin-svelte's block-pattern printer has no arm for a `BinaryExpression` and throws, so no format oracle exists. `prettier_rejects.txt` pins the error.

## Variants

`unformatted_ours_compact` is the space-free authoring of every cell.

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens) and [conformance_prettier_svelte.md §Svelte: operator in a block-pattern array default](../../../../../../docs/conformance_prettier_svelte.md#svelte-operator-in-a-block-pattern-array-default).
