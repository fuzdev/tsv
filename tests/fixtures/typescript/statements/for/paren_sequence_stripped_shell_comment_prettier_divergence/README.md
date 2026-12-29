# Comment below a parenthesized sequence's last operand in a `for` header

The nested-operand companion of
[sequence_clause_paren_line_comment](../sequence_clause_paren_line_comment_prettier_divergence/):
a clause's value is a sequence in its own pair, and the comment sits in a stripped shell further
down that sequence's right edge, at the end of a binary chain (`c1`, `c2`, `c3`) or of a deeper
sequence (`c4`, `c5`).

**tsv** prints the comment once, inside the one pair the sequence keeps, opened on its own
lines. The pair's own gap prints it, so the operands below print none of it.
**Prettier** strips the shells and floats each comment out of the pair.

The authored form (`unformatted_ours_operand_paren`) reaches `input.svelte` in one pass.

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Comment Position Philosophy and
[conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md) §Comment relocation.
