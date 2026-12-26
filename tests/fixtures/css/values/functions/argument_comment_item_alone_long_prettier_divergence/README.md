# argument_comment_item_alone_long_prettier_divergence

The last item of a value is a function on a line of its own, with a comment in its arguments. The
function fits there, but not with the `;` or the ` !important` behind it.

tsv: the function opens its parens (`fn(⏎…⏎);`), every line within 100 columns
Prettier: the function stays flat and the line overruns by what follows it

## Reason

Print width, as for the comment-free value
([function_item_alone_long](../../lists/function_item_alone_long_prettier_divergence/)). A comment in
the arguments changes nothing about where a function opens. At exactly 100 columns the two agree.
See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("Last function item alone on its line").

## Related

- [argument_comment_long](../argument_comment_long/) — the cells where the two agree
