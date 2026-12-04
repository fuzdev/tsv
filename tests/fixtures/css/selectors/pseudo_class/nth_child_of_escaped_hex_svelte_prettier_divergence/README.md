# nth_child_of_escaped_hex_svelte_prettier_divergence

The `An+B of S` side of
[escaped_hex_descendant](../../escaped_hex_descendant_prettier_divergence/): a hex escape owns
one whitespace, its terminator (CSS Syntax 3 §4.3.7), and the descendant combinator inside `S`
is the next one.

- **tsv**: `:nth-child(2n of .a\31  .b)`, both spaces.
- **prettier**: collapses the two to one, merging the two compounds.

Svelte reads `S` as siblings of the `Nth` node, the difference
[nth_child_of](../nth_child_of_svelte_prettier_divergence/) records.

See [conformance_prettier_css.md §CSS: Selectors](../../../../../../docs/conformance_prettier_css.md#css-selectors)
and [conformance_svelte.md §CSS Corrections](../../../../../../docs/conformance_svelte.md#css-corrections).
