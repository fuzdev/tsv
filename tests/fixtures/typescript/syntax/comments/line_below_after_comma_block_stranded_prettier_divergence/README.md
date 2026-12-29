# line_below_after_comma_block_stranded_prettier_divergence

A block comment after a list's comma, with its line ending there, and a line comment below it
(`a, /* c1 */⏎// c2⏎b`). The block stays on the comma's line and the line comment leads the next
item, at declarators, heritage clauses, a `for` header and a sequence. Prettier moves the block
before the comma.

A line comment on the comma's own line is another case: the block does not end its line there —
[member_after_comma_block_then_line](../../../declarations/enum/member_after_comma_block_then_line_prettier_divergence/).

A comment on a line of its own ahead of the comma (`unformatted_ours_comment_own_line`) joins the
item's line, and the one behind the comma still ends that line. Prettier swaps the
two and keeps that form, where tsv puts both ahead of the comma, since a line comment shares the
second one's line (`divergent_variant_comment_own_line`).

The comma on a line of its own with the comment (`unformatted_ours_comma_own_line`) is the same
authoring: tsv puts the comma back behind its item, and the comment stays behind the comma.

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
