# param_run_across_comma_prettier_divergence

A block comment on a line of its own before a parameter's comma, and another behind the comma
(`function f(a⏎/* c1 */, /* c2 */⏎b) {}`), in every parameter list with a body and in a class's
bodyless methods. The other bodyless lists:
[types/comments](../../../types/comments/param_run_across_comma_prettier_divergence/). Both lead the next parameter, in the author's order.
Prettier moves the comment behind the comma ahead of it, so the two change places
(`a /* c2 */, /* c1 */ b`, `variant_reordered`); a line comment behind the comma goes ahead of the
block the same way.

A block behind the comma with nothing on a line of its own before it keeps its place:
[param_after_comma_block_stranded](../param_after_comma_block_stranded_prettier_divergence/).

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
