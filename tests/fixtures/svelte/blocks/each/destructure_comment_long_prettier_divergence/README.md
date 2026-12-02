# destructure_comment_long_prettier_divergence

A block comment in an `{#each}` pattern that breaks for width keeps its entry: before it, after it
(ahead of the comma), or inside a default, a rename or a nested pattern. A pattern a `//` breaks takes
its TypeScript twin's layout ([destructure_own_line_comment](../destructure_own_line_comment_prettier_divergence/)),
and the key after it opens its parens only where it does not fit on the closing line. Prettier drops
the comments and keeps each head on one line.

## Reason

See [conformance_prettier_svelte.md §Svelte: Blocks](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks) for the break order, and
[conformance_prettier_svelte.md §Svelte: destructuring binding-pattern comments](../../../../../../docs/conformance_prettier_svelte.md#svelte-destructuring-binding-pattern-comments)
for the comments prettier drops.
