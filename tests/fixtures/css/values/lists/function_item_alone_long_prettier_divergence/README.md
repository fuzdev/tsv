# function_item_alone_long_prettier_divergence

A value, or one item of a comma list, that ends in a function alone on its line, where the function
fits but what follows it (`;`, ` !important;`, the item's `,`) reaches 101 columns.

tsv: breaks the function inside its parens (`color-mix(⏎\t…⏎);`), every line ≤100
Prettier: leaves the function flat and lets what follows it overrun — 101 columns for a bare `;` or `,`,
more for ` !important;`; once the function itself passes 100 it breaks in the same shape

## Reason

Print width. The function is the only thing on the line, so breaking its arguments is the one way to
hold the limit, and tsv breaks a line whenever it can. Prettier's `fill()` measures its last item on its
own, without what is printed after it. A function that shares its line with the item before
it drops to a line of its own first. A `url()` has no break point and overruns in both.
See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("Last function item alone on its line").

## Related

- [space_separated_long_wrap](../space_separated_long_wrap_prettier_divergence/) — the function shares
  its line with another item, so the break goes between the two
- [space_separated_long_fill](../space_separated_long_fill/) — the widths on either side, where the two agree
- [important_long](../important_long_prettier_divergence/) — the last item is a word or a comment
- [comma_multiline_function_item_long](../comma_multiline_function_item_long/) — an item that is one
  function in a one-per-line list, which Prettier measures with its `,` or `;`
