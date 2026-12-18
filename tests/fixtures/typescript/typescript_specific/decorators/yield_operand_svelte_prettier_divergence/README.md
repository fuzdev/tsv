# Parser correction: a decorated class as the operand of `yield`

`yield @dec class {}` is grammatical. The decorators proposal writes
`ClassExpression : DecoratorList? class BindingIdentifier? ClassTail`, so a decorated
class is an `AssignmentExpression` like any other and `YieldExpression : yield
AssignmentExpression` takes it. tsc reads it that way (`AtToken` is in its
`isStartOfExpression`), and prettier formats it.

acorn-typescript **rejects** it (`Unexpected token` at the `@`): `yield` takes an operand
only when the next token starts an expression, and acorn's `@` token does not say it does.
It accepts the `@` after `await` (`await @dec class {}`), after `yield*`
(`yield* @dec class {}`) and after a prefix operator (`!@dec class {}`). tsv parses every
shape here (`expected_ours.json`; the canonical parser errors → `expected_svelte.json`),
and the tree is the one acorn builds for the parenthesized spelling, positions aside.

prettier formats the input identically but for one line (`output_prettier.svelte`), the
`b` line. The `e` line is an assignment operand, which both tools print in its own pair
(`yield (@dec⏎class {}.x = 1)`); acorn reads that line, and the rest of the input keeps the
shape. `unformatted_ours_compact` writes every line inline, as the author would: tsv breaks
only at the decorator, never between `yield` and `@`. The authored-pair spelling, which acorn
accepts, is [yield_operand_paren](../yield_operand_paren_prettier_divergence/).

## Reason

**Known gap — tsv's, not a sanctioned divergence.** Under an operator (`b`,
`yield @a.b⏎@c⏎class {} % 2`) prettier 3.10 puts the binary operand in a pair of `yield`'s
own, which it breaks open: `yield (⏎@a.b⏎@c⏎class {} % 2⏎)`. That output is the better one —
acorn reads it, and rejects the bare form tsv prints, as written. tsv cannot print the pair
yet: it opens right before the `@`, where tsv's next pass reads it as the author's pair around
the leftmost class and moves it onto the class
([yield_operand_paren](../yield_operand_paren_prettier_divergence/)), so the output would not
be a fixed point. `output_prettier.svelte` records prettier's form until tsv can tell the two
authored pairs apart.

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections) and [conformance_prettier_ts.md §TypeScript](../../../../../../docs/conformance_prettier_ts.md#typescript) (`yield` operand decorated class pair).
