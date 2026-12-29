# list_comma_run_prettier_divergence

A run of block comments that opens on its own line before a type list's comma, with a comment behind
the comma (`A⏎/* c1 */ /* c2 */, /* c3 */⏎B`, `unformatted_ours_run_across_comma`). It leads the next
item whole, in source order: a tuple type, a type-argument list and a type-parameter list. Prettier
moves the last comment before the comma, ahead of the others (`variant_run_across_comma`).

A run behind the comma that ends the comma's own line stays on it instead
([list_after_comma_block_stranded](../list_after_comma_block_stranded_prettier_divergence/)).

See [conformance_prettier.md §Comment Position Philosophy](../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
