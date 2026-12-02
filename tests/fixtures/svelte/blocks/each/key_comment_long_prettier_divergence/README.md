# key_comment_long_prettier_divergence

A comment in an `{#each}` key, in the opened form ([key_long](../key_long_prettier_divergence/)). A
single-line block comment keeps its place and opens the key only for width. A `//` after the key or
inside it, a multi-line block on either side of it, and a block with the key on the line below it
open the parens at any width, with the `)` on its own line at the tag's base. That holds for every
key, a call or a literal included — a literal the author opened keeps its hug bare and takes the
parens with a `//` behind it — since the comment, not the key's own closer, is what ends the line. A
`//` the author wrote after the `(` keeps that line, and one on its own line keeps that; so does a
block glued behind the `(` with the key on the line below it, which hangs the key one level in as
the `//` does. A head that may not wrap — glued behind a tag at the root — breaks for the `//`
alone. A `//` the key's own pair keeps is
[key_stripped_paren_comment](../key_stripped_paren_comment_prettier_divergence/)'s.

The operands of a chain sit flush in every one of these, as in an `if (⏎…⏎)` test. Prettier drops or
moves several of these comments and opens no key.

`unformatted_ours_shell.svelte` writes two of the comments inside a pair the printer strips
(`((/*⏎c⏎*/ fn)(item))`), and leaves the key flush below a block glued behind the `(`, and below
one on its own line.

## Reason

See [conformance_prettier_svelte.md §Svelte: Blocks](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks) and
[conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
