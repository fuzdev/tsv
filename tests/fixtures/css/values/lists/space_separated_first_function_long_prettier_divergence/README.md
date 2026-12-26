# space_separated_first_function_long_prettier_divergence

A space-separated value whose first item is a function, or a group in parens, that doesn't fit on the
colon's line and doesn't fit whole on a line of its own either.

tsv: the function drops to a line of its own under the property and opens there, its `)` and the rest
of the value on one level (`prop:⏎\tfn(⏎\t\ta,⏎\t\tb⏎\t)⏎\t1px;`)
Prettier: the function opens on the colon's line, its arguments two levels in and its `)` one level
below the property (`prop: fn(⏎\t\t\ta,⏎\t\t\tb⏎\t\t)⏎\t\t1px;`)

## Reason

Layout taste. Prettier's shape is what its `indent(fill([…]))` makes of a function that opens where it
stands: the arguments hang two levels under the property, and the `)` lines up with neither the
property nor the function. The drop puts the function's name, its `)` and the items after it on one
level. It is what both formatters print for a function after a word and for one in a grid row, and
what tsv does with a first item that can't break.

The last cells are the shapes where the two agree: a function that is the whole value opens on the
colon's line, and one after a word, in a comma list or in a grid row gets a line of its own from both.
The comma list's member hangs in both, since its line is its own already.
See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("Wide first item").

## Related

- [space_separated_first_function_fitting_long](../space_separated_first_function_fitting_long_prettier_divergence/) —
  the function fits whole on the line it drops to
- [space_separated_wide_first_item_unbreakable_long](../space_separated_wide_first_item_unbreakable_long_prettier_divergence/) —
  the same drop for an item with no break inside it
