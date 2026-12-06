# relational_region_inner_gt_assertion_operand_prettier_divergence

A comparison behind a `>` that may close a type-argument region keeps a pair of its own when its right operand prints an angle-bracket assertion's `<` first.

tsv: `fn(a < b, (c > <U>x))`
Prettier: `fn(a < b, c > <U>x)`, which acorn-typescript reads as the instantiation `a<b, c>` compared with `U` and then with `x`

## Reason

**Semantic preservation.** A comma is the type-argument separator, so a `>` in a later sibling may close the region an earlier sibling's `<` opened. A `(` behind that `>` commits the list for every parser, which is why the assertion's own clarity pair prints bare there ([relational_region_inner_gt_clarity_pair](../relational_region_inner_gt_clarity_pair_prettier_divergence/)); bare, the assertion puts its `<` directly behind the `>`, a token acorn-typescript lets follow a type-argument list where tsc's `canFollowTypeArgumentsInExpression` refuses it. tsc and tsv read two comparisons; acorn-typescript, and so Svelte, read one instantiation. The comparison's own pair ends the region at its `)` before the `<` is read, so every parser reads the output alike. Prettier strips the author's pair, and where it keeps the assertion's (`c > (<U>f<T>)`) its own second pass prints the generic call (`audit_signature.txt`).

The pair is the comparison's at every position that asks one — an argument, a binary operand, a ternary's test, a logical operand — and it stands where the author left it out as well (`fn(a < b, c > <U>x)` prints `fn(a < b, (c > <U>x))`, tsc's reading for every parser).

The controls: with no region open (`fn(a, c > <U>x)`) and behind a `>=`, which closes none, the comparison prints bare; a comparison under `+` keeps the pair the tree owes it.

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Prettier bug index and [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens).
