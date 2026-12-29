# relational_region_number_head_rejected_output_prettier_divergence

The cells of [relational_region_number_head](../relational_region_number_head_prettier_divergence/) where tsc rejects the pair both formatters put around the number: a region opened on a `<<`, an element behind an angle-bracket assertion's `>`, and a `>` inside a pair or a bracket the region holds.

tsv: `fn(a << 1..d, e > (f, g))`
Prettier: `fn(a << (1).d, e > (f, g))`, which tsc rejects

## Reason

**Semantic preservation.** tsc re-scans a `<<` to a `<` and takes the `<` left behind for the start of type parameters. A `(` that opens the operand, or an element behind it, is then a function type's parameter list, and a number is no parameter. With the number bare the attempt fails without an error, and tsc reads the comparisons, as acorn-typescript and tsv do either way. An index is the exception: tsc reads `1[0]` as an indexed access type and rejects the line with either spelling, so no cell holds one behind the `<<`. So the number prints bare at the head of the `<<`'s operand and of each element up to the one holding the `>`. Behind the `>` itself the `(` commits the list as in the sibling fixture, and tsc's recovering parse rejects what follows.

`1!.d` is prettier's own spelling, so those cells match it. A pair the author wrote around the number stays. Prettier's TypeScript parser is tsc's, so its second pass throws on `output_prettier.svelte` and no `audit_signature.txt` exists.

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Prettier bug index and [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "A number behind the `>`").
