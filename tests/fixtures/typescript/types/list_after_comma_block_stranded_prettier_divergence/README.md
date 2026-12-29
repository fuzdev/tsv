# list_after_comma_block_stranded_prettier_divergence

A block comment after an item's comma, with its line ending there (`[A, /* c */⏎B]`), stays on the
comma's line when the list breaks, and the next item goes below it. Prettier moves the comment
before the comma. A tuple type, a type-argument list and a
type-parameter list, each breaking on width. The same lists forced open by a comment:
[tuple](../tuple/element_after_comma_block_stranded_prettier_divergence/),
[type parameters](../type_params/param_after_comma_block_stranded_prettier_divergence/).

A tuple keeps the author's blank line below the comment; the angle-bracket lists keep none.

The comma on a line of its own with the comment (`unformatted_ours_comma_own_line`) is the same
authoring: tsv puts the comma back behind its item, and the comment stays behind the comma.

See [conformance_prettier.md §Comment Position Philosophy](../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
