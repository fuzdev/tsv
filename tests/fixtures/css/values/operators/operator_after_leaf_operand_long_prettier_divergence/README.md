# operator_after_leaf_operand_long_prettier_divergence

A math operator after an operand that cannot break — a word, a number, a dimension — where the
operand plus ` /` or ` *` would end past the print width (101 or 102 columns).

tsv: breaks before the operator, so it leads the continuation line with the operand after it
(`word⏎/ var(…)`), every line at most 100 columns
Prettier: keeps the operator on the operand's line, past the width (`word /`)

Where the operand and its operator fit (100 columns, the first cell of each pair) the two agree.

## Reason

Print width. Prettier folds a space before every math operator into the operand's item
(`printCommaSeparatedValueGroup`'s `isNextMathOperator` arm), so an operator always ends its
operand's line. tsv does the same after a function or a parenthesized group, which breaks inside
its own parens when the operator would not fit
([operator_after_broken_group_long](../operator_after_broken_group_long/)). An operand that
cannot break has no such room, so joining the operator to it could only push the operator past
the width; tsv keeps the break before the operator there instead.
See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("Operator after an unbreakable operand").

## Related

- [space_separated_long_wrap](../../lists/space_separated_long_wrap_prettier_divergence/) — the
  same hard limit for an ordinary space-separated value
