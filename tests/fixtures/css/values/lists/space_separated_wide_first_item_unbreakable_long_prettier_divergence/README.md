# space_separated_wide_first_item_unbreakable_long_prettier_divergence

A space-separated value whose first item doesn't fit on the colon's line and has no break inside it:
a word, a `url(…)`, an operand joined to its operator, a `[…]` block.

tsv: the item drops to a line of its own (`prop:⏎\tword 2px;`)
Prettier: the item stays on the colon's line and overruns by as much as it is wide

## Reason

Print width. The item can't break, so a fresh line is the one way to hold the limit, or to overrun it
by less. At exactly 100 columns the item fits and the two agree.
See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("Wide first item").

## Related

- [space_separated_wide_first_item_long](../space_separated_wide_first_item_long_prettier_divergence/) —
  the same drop for a string, and how the rest of the value packs after it
- [space_separated_first_function_long](../space_separated_first_function_long_prettier_divergence/) —
  the same drop for a function, which can break
