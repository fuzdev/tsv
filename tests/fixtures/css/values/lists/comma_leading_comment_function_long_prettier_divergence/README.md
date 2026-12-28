# comma_leading_comment_function_long_prettier_divergence

A comma list's member that is a comment and one value, a function or a parenthesized group too wide
for its own line.

tsv: the function opens as it does with no comment, its `)` under its name and its arguments one
level in from it (`/* c */⏎fn(⏎\ta,⏎\tb⏎),`)
Prettier: behind any member but the first, the arguments stand two levels in from the name and the
`)` one (`/* c */⏎fn(⏎\t\ta,⏎\t\tb⏎\t),`); inside an at-rule the function is indented once more

## Reason

The comment annotates the member, so the member stands beneath it laid out as it would be alone. Both
formatters print a function that is the whole member with its `)` under its name, and prettier
prints it so behind the first member's comment too, which stands on the colon's line
([comma_first_leading_comment_function_long](../comma_first_leading_comment_function_long/)). In a
later member the comment and the function are two words of one fill, whose indent for wrapped lines
prettier leaves on the function's own.

The 101-column cells differ in one more way, the comma: prettier measures the function without the `,`
behind it, so its line runs one column past the print width
([conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values),
"Space-separated value wrap").

Controls: a member of more than one value, which is a wrapped run with no comment too — a word ahead
of the function or behind it, a comment behind it, an operator glued ahead of it (`100%-fn(…)`) — a
function in brackets (`[fn(…)]`), which prettier reads as several values, and the 100-column cells.
See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("Function behind its item's leading comment").

## Related

- [argument_leading_comment_function_long](../../functions/argument_leading_comment_function_long_prettier_divergence/) —
  the same rule for a function's arguments
- [comma_leading_comment_long](../comma_leading_comment_long/) — members of several words, a word
  behind the function among them, where the two agree
- [comma_leading_comment_in_atrule_long](../comma_leading_comment_in_atrule_long_prettier_divergence/) —
  the level the member itself takes inside an at-rule
