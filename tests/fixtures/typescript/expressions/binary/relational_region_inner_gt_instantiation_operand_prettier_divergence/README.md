# relational_region_inner_gt_instantiation_operand_prettier_divergence

An instantiation operand behind a `>` that may close a type-argument region prints bare: the clarity pair both formatters put around an instantiation operand elsewhere is, there, the `(` that turns two comparisons into one generic call.

tsv: `fn(a < b, c > f<T>)`
Prettier: `fn(a < b, c > (f<T>))`, which is the call `fn(a<b, c>(f<T>))`

## Reason

**Semantic preservation.** A comma is the type-argument separator, so a `>` in a later sibling closes the region an earlier sibling's `<` opened, and a `(` past that `>` commits the list on any line. Prettier 3.10 pairs an instantiation operand under every non-logical binary operator, a bare `f<T>` (except on the right of `in` / `instanceof`), or one behind a prefix operator or an `await` (there on the right of `in` / `instanceof` too), and behind such a `>` that pair makes the line one argument where the author wrote two. Prettier's own second pass prints the call (`audit_signature.txt`). This is the instantiation cell of [relational_region_inner_gt_clarity_pair](../relational_region_inner_gt_clarity_pair_prettier_divergence/), and tsv answers it the same way: the operand prints bare.

It differs from that fixture in one respect: the pair is withheld even where the author wrote it (`unformatted_ours_authored_pair`). An instantiation operand's pair is the comparison's LAST token, so whether the comparison takes a pair of its own is for the token past it to decide, and only the bare spelling lets it ask. Ahead of a follower that does not join the instantiation's `>` the comparison prints bare (`fn(a < b, c > f<T> == d)`, `&& d`, `? d : e`); ahead of one that does (`>=`, `<`) it keeps its pair, `fn(a < b, (c > f<T>) >= d)`, which prettier prints as the call `fn(a<b, c>(f<T>) >= d)`.

The controls: `b1` is a comparison no list can be read from (an operator inside the region), which the rule reaches all the same since it is keyed on which regions are open; `b2` and `b3` stand behind a `>` no region reaches and keep prettier's pair.

An angle-bracket assertion's instantiation operand is left out: printed bare, it puts its `<` behind the `>`, which gives the comparison a pair of its own (`fn(a < b, (c > <U>f<T>))`) — [relational_region_inner_gt_assertion_operand](../relational_region_inner_gt_assertion_operand_prettier_divergence/).

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Prettier bug index and [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens).
