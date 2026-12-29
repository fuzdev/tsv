# pre_block_head_sequence_comma_block_prettier_divergence

A block comment after an operand's comma, with its line ending there, in a sequence a `//` breaks,
inside a block head in a whitespace-sensitive element (`<pre>`). The head drops the breaks it can do
without, but not this one: the block stays on the comma's line and the next operand, or the comment
that leads it, goes below, as outside `<pre>`
([operand_after_comma_block_stranded](../../../typescript/expressions/sequence/operand_after_comma_block_stranded_prettier_divergence/)).
Joined onto the block's line, the rest of the gap would read as one run with it on the next pass.

Prettier moves the block before the comma, and ejects a line comment out of the element once the
operand joins its line
([pre_block_head_sequence_line_comment](../pre_block_head_sequence_line_comment_prettier_divergence/)).

See [conformance_prettier.md §Comment Position Philosophy](../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_svelte.md §Svelte: Blocks](../../../../../docs/conformance_prettier_svelte.md#svelte-blocks).
