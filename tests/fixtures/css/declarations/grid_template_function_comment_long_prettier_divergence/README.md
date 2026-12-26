# grid_template_function_comment_long_prettier_divergence

A `grid` / `grid-template*` value authored on one line past the print width, holding both a function
and a comment, in the function's arguments or beside it.

tsv: breaks after the colon and packs the value into rows, and a function too wide for its row opens
its parens there
Prettier: never breaks between a grid value's members, so only the function opens, its parens on the
colon's line (`prettier_variant_colon_line`)

## Reason

Print width, the same as for the comment-free value
([grid_template_wrap_long](../grid_template_wrap_long_prettier_divergence/)). The row form is one
both formatters keep once it is authored. What the function's row is measured with (its `;`, its
` !important`) is the same with and without a comment: 100 columns stays flat, 101 opens.
See [conformance_prettier_css.md §CSS: Values](../../../../../docs/conformance_prettier_css.md#css-values)
("Grid value wrap").

`unformatted_ours_one_line` holds the values whose function comes last and
`unformatted_ours_one_line_inner` those where a track follows it: there prettier needs two passes,
since its first output puts that track on a line of its own, which it then reads as a row.
