# element_after_comma_block_stranded_prettier_divergence

A block comment after an element's comma, with its line ending there (`[a, /* c */⏎b] = c`), stays on the
comma's line when the pattern breaks, and the next element goes below it. Prettier moves the comment
before the comma. Array and object patterns take
the array literal's
[element_after_comma_block_stranded](../../arrays/element_after_comma_block_stranded_prettier_divergence/)
rule, in a declaration and as an assignment target.

With a blank line below the comment:
[object_after_comma_block_blank](../object_after_comma_block_blank_prettier_divergence/). A pattern
that fits prints on one line:
[end_of_line_block_comment](../end_of_line_block_comment_prettier_divergence/).

The comma on a line of its own with the comment (`unformatted_ours_comma_own_line`) is the same
authoring: tsv puts the comma back behind its item, and the comment stays behind the comma.

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
