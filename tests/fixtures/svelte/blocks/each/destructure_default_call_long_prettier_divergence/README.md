# destructure_default_call_long_prettier_divergence

A long `{#each}` pattern with a default (or computed) value that could break itself: the pattern
breaks first, one entry per line, and the value breaks only if its own line is still over
printWidth. A lone object entry opens its braces ahead of the value too; a lone array element never
opens its brackets, so there the value is what breaks. A value broken at any width (a block body)
opens nothing around it, and a key with no break of its own behind a head call still opens
after it where its line is over printWidth.

Prettier rejects the input: prettier-plugin-svelte's pattern printer has no arm for a call, a binary
or an arrow in a default and throws (`unknown node type`).

## Reason

See [conformance_prettier_svelte.md §Svelte: Blocks](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks)
and [conformance_prettier.md §Print Width Philosophy](../../../../../../docs/conformance_prettier.md#print-width-philosophy).
