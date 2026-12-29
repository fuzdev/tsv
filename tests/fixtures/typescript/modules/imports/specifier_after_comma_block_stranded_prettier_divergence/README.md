# specifier_after_comma_block_stranded_prettier_divergence

A block comment after a specifier's comma, with its line ending there (`{ a, /* c */⏎b }`), stays on the
comma's line when the list breaks, and the next specifier goes below it. Prettier moves the comment
before the comma. Imports, exports and
import attributes alike. An attribute list keeps the author's blank line below the comment, as it
keeps one between two attributes; a specifier list keeps none.

A list that fits prints on one line:
[specifier_end_of_line_block_comment](../specifier_end_of_line_block_comment_prettier_divergence/).

In an attribute list a blank line written ahead of the comma
(`unformatted_ours_blank_ahead_of_comma`) is kept too, below the comment.

The comma on a line of its own with the comment (`unformatted_ours_comma_own_line`) is the same
authoring: tsv puts the comma back behind its item, and the comment stays behind the comma.

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
