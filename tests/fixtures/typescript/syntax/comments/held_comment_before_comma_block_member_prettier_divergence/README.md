# held_comment_before_comma_block_member_prettier_divergence

A comment in a pair the output drops, floated past the `)` of a sequence with a member behind it
(`[(c, (d // c1⏎)).e, /* c2 */⏎f]`). tsv prints it at the line's end, behind the comma, so the block
after the comma leads the next item and the two keep their source order, as in
[held_comment_before_comma_block](../held_comment_before_comma_block_prettier_divergence/).

Prettier prints the first comment ahead of the member and moves the block before the comma. It keeps
that form, where tsv sets the member one level in (`divergent_variant_stripped_pair`).

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
