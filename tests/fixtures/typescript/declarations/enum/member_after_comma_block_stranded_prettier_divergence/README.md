# member_after_comma_block_stranded_prettier_divergence

A block comment after a member's comma, with its line ending there (`A, /* c */⏎B`), stays on the
comma's line when the enum body breaks, and the next member goes below it. Prettier moves the comment
before the comma. An enum body always
breaks, so the comment always stays there. The author's blank line below it is kept.

A comment on its own line before the comma leads the next member, and the run behind it follows
(`unformatted_ours_run_across_comma`), so the comments keep their order. Prettier moves the second
before the comma, ahead of the first (`variant_run_across_comma`).

A blank line written ahead of the comma (`unformatted_ours_blank_ahead_of_comma`) is kept too, below
the comment.

The comma on a line of its own with the comment (`unformatted_ours_comma_own_line`) is the same
authoring: tsv puts the comma back behind its item, and the comment stays behind the comma.

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
