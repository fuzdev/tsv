# operand_after_comma_block_stranded_prettier_divergence

A block comment after an operand's comma, with its line ending there (`(a, /* c */⏎b)`), stays on the
comma's line when the sequence breaks, and the next operand goes below it. Prettier moves the comment
before the comma. The same in a sequence
that breaks on width and in one a line comment breaks.

A comment on a line of its own ahead of the comma (`unformatted_ours_comment_own_line`) joins the
item's line, and the one behind the comma still ends that line. Prettier swaps the
two, and both keep that form (`variant_comment_own_line`).

The comma on a line of its own with the comment (`unformatted_ours_comma_own_line`) is the same
authoring: tsv puts the comma back behind its item, and the comment stays behind the comma.

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
