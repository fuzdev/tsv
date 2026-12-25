# relational_sibling_authored_pair_logical_chain_long_prettier_divergence

The width half of [relational_sibling_authored_pair_logical_chain](../relational_sibling_authored_pair_logical_chain_prettier_divergence/): the kept pair is one operand of the chain around it, so the outer chain breaks around it and the inner one breaks inside it.

tsv: `aaa… &&⏎\t(bbb… && c < d),`
Prettier: `aaa… &&⏎\tbbb… &&⏎\tc < d,`

## Reason

**Semantic preservation**, as in the main fixture; the line break ahead of the comma changes nothing, and `audit_signature.txt` pins prettier's second pass printing the generic call for every cell.

The first call is exactly 100 columns and stays on one line; the second is one `b` longer, so its list breaks one element a line. Prettier's line is two columns shorter, so it keeps both on one line. In the third the element is too wide and breaks after the outer `&&`, the pair whole on its own line. In the fourth the pair is too wide for a line and its own `&&` breaks, one level deeper.

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "An authored pair around an earlier comma sibling").
