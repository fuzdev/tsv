# destructure_held_comment_before_comma_block_prettier_divergence

A block comment after an entry's comma usually stays on the comma's line when an `{#each}` pattern
breaks ([destructure_after_comma_block_stranded](../destructure_after_comma_block_stranded_prettier_divergence/)).
Where the entry ends on a comment inside a pair the output drops, that comment waits for the line's
end and the block would print ahead of it, so the block leads the next entry, as in an array or an
object literal
([held_comment_before_comma_block](../../../../typescript/syntax/comments/held_comment_before_comma_block_prettier_divergence/)).
A held comment that is a block with nothing on its line but itself prints at the entry's end, ahead
of the comma, and the block behind the comma leads the next entry there too.
Where the output drops no pair, the comment prints inside and the usual rule holds.

Prettier throws on the input (`prettier_rejects.txt`): prettier-plugin-svelte's block-pattern printer
has no case for a binary expression as a default value.

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_svelte.md §Svelte: destructuring binding-pattern comments](../../../../../../docs/conformance_prettier_svelte.md#svelte-destructuring-binding-pattern-comments).
