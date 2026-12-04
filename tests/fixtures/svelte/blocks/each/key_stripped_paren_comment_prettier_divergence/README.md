# key_stripped_paren_comment_prettier_divergence

A `//` inside a grouping pair the printer would strip, at the end of the sole hugged arrow of a call
key (`(fn((a) => a || (b // c⏎)))`). Stripped, the comment is carried to the key's end in the layout
that hugs the arrow and stays in the argument list in the layout that does not. Behind the hugged key
it is a comment beside the key, which opens the key's parens
([key_comment_long](../key_comment_long_prettier_divergence/)) — so the two layouts would read back as
different keys.

- **tsv**: keeps the author's pair around the `//` and opens it, the shape a pair the operand requires
  takes and the one an `{#each}` head with no `as` gives the same comment
  ([no_as_stripped_paren_comment](../no_as_stripped_paren_comment_prettier_divergence/)). A same-line
  block stays with the operand and the pair strips; an own-line block strips with it too, landing
  behind the call, since a block ends no line. A pair whose `//` the key's own list flushes strips,
  and a key that opens its own parens takes the `//` on its own line inside them.
- **prettier**: strips the pair and moves the `//` past the head's `}`, into the block's body, where it
  is page text; its next pass moves it again.

`unformatted_ours_shell.svelte` is the pair as authored on one line.

See
[conformance_prettier_svelte.md §Svelte: Blocks](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks)
and
[conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
