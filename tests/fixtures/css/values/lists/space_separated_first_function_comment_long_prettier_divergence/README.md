# space_separated_first_function_comment_long_prettier_divergence

A space-separated value holding a comment, whose first item is a function, or a group in parens, that
fits neither on the colon's line nor whole on a line of its own. The comment stands in the function,
before it or after it.

tsv: the function drops to a line of its own under the property and opens there, a comment before it
staying on the colon's line (`prop: /* c */⏎\tfn(⏎\t\ta,⏎\t\tb⏎\t)⏎\t1px;`)
Prettier: the function opens on the colon's line, its arguments two levels in and its `)` one level
below the property (`prop: /* c */ fn(⏎\t\t\ta,⏎\t\t\tb⏎\t\t)⏎\t\t1px;`)

## Reason

Layout taste, the same as for the comment-free value
([space_separated_first_function_long](../space_separated_first_function_long_prettier_divergence/)). A
comment is an item of the value, so one after a function that is otherwise the whole value makes the
function a first item, and one before it leaves the function to a line of its own. Prettier reads a
comment before the value as part of the colon, so there the function opens as a whole value does.
See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("Wide first item").
