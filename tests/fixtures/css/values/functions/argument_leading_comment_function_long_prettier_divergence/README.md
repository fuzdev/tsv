# argument_leading_comment_function_long_prettier_divergence

A function's argument that is a comment and one value, a function too wide for its own line.

tsv: the inner function opens as it does with no comment, its `)` under its name and its arguments
one level in from it (`/* c */⏎gn(⏎\ta,⏎\tb⏎),`)
Prettier: the arguments stand two levels in from the name and the `)` one
(`/* c */⏎gn(⏎\t\ta,⏎\t\tb⏎\t),`), the first argument's included; inside an at-rule the inner
function is indented once more

## Reason

The rule a comma list's member follows: the comment annotates the argument, which is laid out beneath
it as it would be alone. Each nested comment costs prettier's form one more level, so the arguments
of the inner function drift from the function they belong to.

See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("Function behind its item's leading comment").

## Related

- [comma_leading_comment_function_long](../../lists/comma_leading_comment_function_long_prettier_divergence/) —
  the same rule for a comma list's members
- [argument_leading_comment_long](../argument_leading_comment_long/) — arguments of several words,
  where the two agree
