# head_callback_brace_comment_prettier_divergence

A block comment on a block-bodied callback's `{` line inside a block head, with the first
statement on the next line (`{#if fn(() => { /* c */⏎return a;⏎})}`). tsv moves the comment to
its own line above the statement, as it does for the same callback in `<script>` or an `{expr}`
tag. Prettier lays a block head out flat, so the line between the comment and the statement
prints as a space and the comment joins the statement's line (`/* c */ return a;`) — a form it
gives this authoring only in a block head. The same flat layout joins a run of block comments
written on their own line above the first statement (`/* c1 */ /* c2 */⏎return a;`), which tsv
keeps on its line. Both formatters keep the joined form when the author writes it
(`variant_glued`). Covers `{#if}` (an arrow and a `function` callback), `{#each}`, `{#await}` and
`{#key}`.

## Reason

See [conformance_prettier_svelte.md §Svelte: Blocks](../../../../../docs/conformance_prettier_svelte.md#svelte-blocks).

## Related

- [callback_block_body_brace_line_block_comment](../../../typescript/expressions/calls/callback_block_body_brace_line_block_comment/) — the same authorings in `<script>` and an `{expr}` tag, where both formatters move a lone comment to its own line and keep a run on its line
