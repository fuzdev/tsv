# relational_region_closer_authored_pair_shift_prettier_divergence

[relational_region_closer_authored_pair](../relational_region_closer_authored_pair_prettier_divergence/) with shifts: a `>>` that closes the two regions a `<<` opens, and a `>>>` that closes three. The pair stays; prettier strips it, and its stripped output is one tsc's parser rejects.

tsv: `fn(a << b, (c >> (d, e)))`
Prettier: `fn(a << b, c >> (d, e))`

## Reason

**Semantic preservation.** tsc re-scans a `<<` to a `<` where it looks for type arguments, so to tsc the stripped line starts a type-argument list it cannot finish (`'(' expected`). acorn-typescript reads the shifts there, and tsv does behind a `<<`; behind the `>>>` tsv rejects the stripped line too. With the author's pair every parser reads the shifts. The cells are a call, an operator behind the pair, a template follower, an array, and the `>>>`.

Prettier parses a script with tsc's parser, so it throws on its own output: the chain stops at `output_prettier.svelte` and no `audit_signature.txt` can follow it, the erroring pass F4b tolerates.

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "An authored pair around the closer") and [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Prettier bug index.
