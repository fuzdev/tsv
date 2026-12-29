# property_after_comma_block_stranded_prettier_divergence

A block comment after a property's comma, with its line ending there (`{ a: 1, /* c */⏎b: 2 }`), stays on the
comma's line when the object breaks, and the next property goes below it. Prettier moves the comment
before the comma. The array literal's
[element_after_comma_block_stranded](../../arrays/element_after_comma_block_stranded_prettier_divergence/)
rule. The run ends at the first comment with a newline after it; what is below leads the next
property (`d`, `e`).

An object that fits prints on one line:
[property_end_of_line_block_comment](../property_end_of_line_block_comment_prettier_divergence/).

The comma on a line of its own with the comment (`unformatted_ours_comma_own_line`) is the same
authoring: tsv puts the comma back behind its item, and the comment stays behind the comma.

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
