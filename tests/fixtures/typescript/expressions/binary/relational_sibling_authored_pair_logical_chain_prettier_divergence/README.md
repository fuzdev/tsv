# relational_sibling_authored_pair_logical_chain_prettier_divergence

A pair inside a chain of one logical operator stays when it holds the `<` of a type-argument region a later comma sibling's `>` may close. Prettier rebalances the chain, which strips the pair, and its own next pass prints the line as a generic call.

tsv: `check(a && (b && lo < hi), max > (hi - lo) * step)`
Prettier: `check(a && b && lo < hi, max > (hi - lo) * step)`, which its second pass prints as `check(a && b && lo<hi, max>(hi - lo) * step)`

## Reason

**Semantic preservation.** `a && (b && c)` and `a && b && c` have one value, so both formatters print the second everywhere else. Here the pair's `)` is also what ends the region: without it the `<` reaches the later `>` across the comma, and tsc, acorn-typescript and tsv all read `check` called with ONE argument. It is the rule of [relational_sibling_authored_pair_nested](../relational_sibling_authored_pair_nested_prettier_divergence/), with no exception for a chain the printer would flatten. `audit_signature.txt` pins prettier's second pass printing the generic call for every cell.

The cells are the three logical operators, a call, an array, a sequence, a `for` header, an arrow's body, two pairs nested on the way down to the comparison, a comparison in a pair of its own, a block comment on each side of the pair, and the three template positions.

## Variants

`unformatted_ours_compact` is the space-free authoring of every cell. `unformatted_ours_inside_pair` writes the trailing comment before the pair's `)`; tsv prints it behind, as for every kept pair.

The width half is [relational_sibling_authored_pair_logical_chain_long](../relational_sibling_authored_pair_logical_chain_long_prettier_divergence/).

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "An authored pair around an earlier comma sibling") and [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §The dual-stable remainder, enumerated (item 8).
