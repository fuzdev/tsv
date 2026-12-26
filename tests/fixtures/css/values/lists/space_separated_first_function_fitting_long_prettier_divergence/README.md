# space_separated_first_function_fitting_long_prettier_divergence

A space-separated value whose first item is a function that doesn't fit on the colon's line but does
on a line of its own.

tsv: the function drops to a line of its own and stays flat, and the rest of the value fills on from it
(`prop:⏎\tfn(a, b) 2px 3px;`)
Prettier: the function opens on the colon's line, its arguments two levels in and its `)` one level
below the property (`prop: fn(⏎\t\t\ta,⏎\t\t\tb⏎\t\t)⏎\t\t2px 3px;`)

## Reason

Layout taste. The value reads on one line where it can. An operator behind the function is joined to
it, so it counts toward the width. At exactly 100 columns on the colon's line the function stays
there and the two agree.
See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("Wide first item").

## Related

- [space_separated_first_function_long](../space_separated_first_function_long_prettier_divergence/) —
  the function doesn't fit there either, and opens after the drop
- [space_separated_wide_first_item_long](../space_separated_wide_first_item_long_prettier_divergence/) —
  the same drop for a string
