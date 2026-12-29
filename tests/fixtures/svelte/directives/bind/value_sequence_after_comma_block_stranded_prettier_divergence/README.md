# value_sequence_after_comma_block_stranded_prettier_divergence

A block comment after the comma of a `bind:` function-binding sequence, with its line ending there
(`get, /* c */⏎set`), stays on the comma's line, and the next operand goes below it, as in an
array
([element_after_comma_block_stranded](../../../../typescript/expressions/arrays/element_after_comma_block_stranded_prettier_divergence/)).
Prettier moves the comment before the comma and joins the operands.

The author's blank line below the comment is kept.

Behind an operand ending on a comment in a pair the output drops, the block would print ahead of that
comment, so it leads the next operand instead
([held_comment_before_comma_block](../../../../typescript/syntax/comments/held_comment_before_comma_block_prettier_divergence/)).

Behind a multi-line block ahead of the comma nothing is held, even where the operand's comment comes
from a pair the output drops, so the block stays on the comma's line.

A block behind a multi-line one (`get, /* c1⏎c1 */ /* c2 */⏎set`) stays on the comma's line with it.
Prettier moves both before the comma.

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
