# kept_pair_comment_before_comma_block_prettier_divergence

A block comment after an item's comma, with its line ending there, stays on the comma's line
([element_after_comma_block_stranded](../../../expressions/arrays/element_after_comma_block_stranded_prettier_divergence/)),
and that holds where the item has a pair the output keeps, ending on a line comment
(`[(⏎A | B // c1⏎)[], /* c2 */⏎C]`). The kept pair prints the comment on a line of its own inside, so
nothing waits for the line's end behind the item. A comment in a pair the output drops does wait, and
behind it an array's block leads the next element
([held_comment_before_comma_block](../held_comment_before_comma_block_prettier_divergence/)).

Prettier moves the block before the comma.

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
