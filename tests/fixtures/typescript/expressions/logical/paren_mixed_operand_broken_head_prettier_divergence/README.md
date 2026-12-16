# paren_mixed_operand_broken_head_prettier_divergence

A parenthesized logical pair of a different operator (`(call(…) ?? false)`) as an operand of a logical chain, whose head
ends on a forced break (a block-bodied callback, a broken object). tsv keeps the tail on the head's closing line when it
fits. Prettier breaks before it.

- **tsv**: `ok &&⏎(list.some((item) => {⏎…⏎}) ?? false);`, the same as the pair under `+`
- **Prettier**: `ok &&⏎(list.some((item) => {⏎…⏎}) ??⏎\tfalse);`

Prettier's `printBinaryishExpressionPart` (`print/binaryish.js`) gives an operand's `operator line right` its own group
only when `parent.type !== node.type`, which compares node types, not operators. A `??` or `||` pair under `&&` is a
`LogicalExpression` under a `LogicalExpression`, so its tail goes ungrouped though the pair can never join the
parent's chain. The head's forced break then breaks the line before the tail. Under `+`, or with no logical parent,
the tail keeps its group and prettier glues it the way tsv does.

A pair whose own chain has more than one tail operand (`(… ?? fallback ?? false)`), or whose forced break is in the
tail (`(fallback ?? list.some(…))`), breaks the same way in both formatters.

## Reason

Design choice: the pair lays out the same whichever operator encloses it.

See [conformance_prettier_ts.md §TypeScript](../../../../../../docs/conformance_prettier_ts.md#typescript) (Mixed logical operand with a broken head).
