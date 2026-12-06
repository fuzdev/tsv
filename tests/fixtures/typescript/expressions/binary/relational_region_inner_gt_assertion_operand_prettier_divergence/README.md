# relational_region_inner_gt_assertion_operand_prettier_divergence

A comparison behind a `>` that may close a type-argument region keeps a pair of its own when its right operand prints an angle-bracket assertion's `<` first.

tsv: `fn(a < b, (c > <U>x))`
Prettier: `fn(a < b, c > <U>x)`, which acorn-typescript reads as the instantiation `a<b, c>` compared with `U` and then with `x`

## Reason

**Semantic preservation.** A comma is the type-argument separator, so a `>` in a later sibling may close the region an earlier sibling's `<` opened. A `(` behind that `>` commits the list for every parser, which is why the assertion's own clarity pair prints bare there ([relational_region_inner_gt_clarity_pair](../relational_region_inner_gt_clarity_pair_prettier_divergence/)); bare, the assertion puts its `<` directly behind the `>`, a token acorn-typescript lets follow a type-argument list where tsc's `canFollowTypeArgumentsInExpression` refuses it. tsc and tsv read two comparisons; acorn-typescript, and so Svelte, read one instantiation. The comparison's own pair ends the region at its `)` before the `<` is read, so every parser reads the output alike. Prettier strips the author's pair, and where it keeps the assertion's (`c > (<U>f<T>)`) its own second pass prints the generic call (`audit_signature.txt`).

The pair is the comparison's at every position that asks one — an argument, a binary operand, a ternary's test, a logical operand — and it stands where the author left it out as well (`fn(a < b, c > <U>x)` prints `fn(a < b, (c > <U>x))`, tsc's reading for every parser).

The rule rides the parser's "may close a type-argument region" flag, a deliberate superset (no model of which tokens tsc's recovering list parse takes), so it also pairs where no parser misreads the bare spelling: `x = a < b && (c > <U>x)` (`b && c` is no type, so acorn-typescript reads two comparisons too), and likewise behind a ternary's test or as an object literal's value. The pair there is the superset's cost — harmless, since the output is a fixed point that every parser reads as the same tree — and the cell marks it. Inside an array literal or a nested sequence it is load-bearing: acorn-typescript reads `x = [a < b, c > <U>x]` and `x = (a < b, c > <U>x)` as an instantiation, just as it does an argument list.

The controls: with no region open (`fn(a, c > <U>x)`) and behind a `>=`, which closes none, the comparison prints bare; a comparison under `+` keeps the pair the tree owes it.

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Prettier bug index and [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens).
