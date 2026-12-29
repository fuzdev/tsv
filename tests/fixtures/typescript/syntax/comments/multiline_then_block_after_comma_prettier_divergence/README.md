# multiline_then_block_after_comma_prettier_divergence

A block comment behind a multi-line one after a list's comma, with the line ending there
(`a, /* c1⏎c1 */ /* c2 */⏎b`). Both stay on the comma's line and the next item goes below, in every
comma list, as a single block there does
([element_after_comma_block_stranded](../../../expressions/arrays/element_after_comma_block_stranded_prettier_divergence/)).
Prettier moves both before the comma. A line comment behind the multi-line one stays on that line in
the same way, and there prettier moves only the multi-line comment.

One case has the multi-line comment ahead of the comma, behind a type whose kept pair ends on a line
comment. The block stays on the comma's line there, also where the multi-line comment is written
inside a pair the output drops (`unformatted_ours_pair`). A kept pair prints its own comment, so the
block stays without the multi-line comment too
([kept_pair_comment_before_comma_block](../kept_pair_comment_before_comma_block_prettier_divergence/)).

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
