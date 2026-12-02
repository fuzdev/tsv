# typed_context_destructured_long_prettier_divergence

A long `{#each}` head whose destructuring pattern carries a type annotation. The annotation stays on
the pattern's closing line (`}: T, index (a)}`), and the pattern breaks before a type literal in it
does. The order of the breaks is [destructure_long](../destructure_long_prettier_divergence/)'s; a
typed pattern of two bare entries opens before a head call, with a plain key or none, where an
untyped one waits for it. TypeScript in the key rather than the pattern changes nothing: a
non-null key (`organization!.id`) waits as its member chain does. Prettier keeps every head on one
line.

`unformatted_ours_hanging.svelte` holds the heads with the key hung off its `(` or the head
expression broken ahead of the pattern.

## Reason

See [conformance_prettier_svelte.md §Svelte: Blocks](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks)
and [conformance_prettier.md §Print Width Philosophy](../../../../../../docs/conformance_prettier.md#print-width-philosophy).
