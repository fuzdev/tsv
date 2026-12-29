# destructure_after_comma_block_stranded_prettier_divergence

A block comment after an entry's comma, with its line ending there (`{ a, /* c */⏎b }`), stays on the
comma's line when an `{#each}` pattern breaks for width, and the next entry goes below it. An array
does the same
([element_after_comma_block_stranded](../../../../typescript/expressions/arrays/element_after_comma_block_stranded_prettier_divergence/)).
Prettier drops the comments and keeps each head on one line.

- The comma on a line of its own with the comment (`unformatted_ours_comma_own_line`) goes back behind
  its entry, and a comment on its own line ahead of the comma joins the entry's line
  (`unformatted_ours_comment_own_line`).
- A blank line below the comment is not kept (`unformatted_ours_blank`), as none is between two
  entries of these patterns.
- Ahead of a hole the comment slides to the next entry (`unformatted_ours_before_hole`).

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_svelte.md §Svelte: destructuring binding-pattern comments](../../../../../../docs/conformance_prettier_svelte.md#svelte-destructuring-binding-pattern-comments).
