# cast_first_operand_shell_comment_prettier_divergence

A sequence under `as` / `satisfies` with a comment ahead of its first operand and another inside
a pair the author wrote around that operand (`(/* c1 */⏎(/* c2 */⏎a), b) as A`).

- **tsv** drops the operand's redundant pair and keeps both comments, in order, inside the one
  pair the sequence prints. Two comments ahead of the operand open that pair, whether or not the
  second had a pair of its own.
- **Prettier** hoists the run in front of the pair (`/* c1 */⏎/* c2 */⏎(a, b) as A`), which moves
  it from the operand to the whole cast. From the doubled authoring it prints the second comment
  against the operand first and needs another pass
  (`audit_signature_operand_paren.txt`).

A first operand that prints a pair of its own (`(a = b)`) takes the run ahead of that pair
(`g1`). A `/** @type {T} */` comment stays inside it (`g2`, `g3`), since ahead of the pair it
would cast the assignment, and doesn't count toward opening the sequence's pair. Neither does a
block glued to the operand inside that pair (`g5`) or inside one further down the operand
(`g6`). A block between the JSDoc type and the operand keeps its place behind the type (`g7`).
Where the cast is itself the first operand of a sequence, the comment leads that sequence's
pair, outside both (`g8`).

Two controls hold the neighbouring layouts. With no comment ahead of the inner pair (`e1`,
`e2`) both formatters print the operand's comment in front of the sequence's pair. One block
glued to the operand (`f1`) stays inside a pair that stays flat.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
and [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).

## Related

- [cast_operand_leading_line_comment](../cast_operand_leading_line_comment_prettier_divergence/) — a single run ahead of the first operand
- [operand_edge_comment](../operand_edge_comment_prettier_divergence/) — the same relocation in the other positions a sequence prints its pair
