# binary_operand_operator_line_comment_first_gap_prettier_divergence

A line comment in a binary chain's **first** operand→operator gap inside a
Svelte expression tag, an attribute value and an `{#if}` head, where the chain
takes a continuation indent.

**tsv**: keeps the comment trailing the first operand and drops the operator
into the continuation indent, beside the operators of later gaps:

```
{a // c
	?? b ??
	d}
```

**Prettier**: relocates the comment past the operator:

```
{a ?? // c
	b ??
	d}
```

In the `{#if}` head prettier moves the comment out of the head into the
markup (`{#if a ?? [1]} // c`), where it renders as text, and does not settle
in one pass; `audit_signature.txt` pins its chain.

## Reason

The comment's position is the cataloged keep-position divergence; the forced
line belongs to the continuation, so it takes the continuation's indent rather
than the tag's own column. The TypeScript positions are
[operand_operator_line_comment_first_gap](../../../typescript/expressions/binary/operand_operator_line_comment_first_gap_prettier_divergence/).

See [conformance_prettier_ts_comments.md](../../../../../docs/conformance_prettier_ts_comments.md) §Comment relocation
("Binary operand to operator line comment").
