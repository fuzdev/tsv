# relational_region_closer_authored_pair_regex_follow_prettier_divergence

[relational_region_closer_authored_pair](../relational_region_closer_authored_pair_prettier_divergence/) with a regular expression behind the closing `>`: the pair stays, and prettier's stripped output is one no parser accepts.

tsv: `fn(a < b, (c > /r/.test(d)) && e)`
Prettier: `fn(a < b, c > /r/.test(d) && e)`

## Reason

**Semantic preservation.** Without the pair the `<` and the `>` bound a type-argument list, and no expression can go on with a `/` straight after such a list, so tsc, acorn-typescript, Svelte and tsv all reject prettier's line. The rule does not read the follower, so a regular expression needs no case of its own. The cells are the bare element, an operator behind the pair, and an array.

Prettier throws on its own output, so its chain stops at `output_prettier.svelte` and no `audit_signature.txt` can follow it, the erroring pass F4b tolerates.

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "An authored pair around the closer") and [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Prettier bug index.
