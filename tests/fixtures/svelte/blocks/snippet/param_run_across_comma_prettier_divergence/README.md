# param_run_across_comma_prettier_divergence

A block comment on a line of its own before a `{#snippet}` parameter's comma, and another behind the
comma (`{#snippet s(a⏎/* c1 */, /* c2 */⏎b)}`). Both lead the next parameter, in the author's order.
Prettier moves the comment behind the comma ahead of it, so the two change places
(`a /* c2 */, /* c1 */ b`, `variant_reordered`); a line comment behind the comma goes ahead of the
block the same way.

A block behind the comma with nothing on a line of its own before it keeps its place:
[param_after_comma_block_stranded](../../../../typescript/syntax/comments/param_after_comma_block_stranded_prettier_divergence/).

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
