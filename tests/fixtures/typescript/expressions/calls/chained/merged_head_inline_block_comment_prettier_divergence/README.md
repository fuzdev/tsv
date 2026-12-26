# merged_head_inline_block_comment_prettier_divergence

A block comment written on the head's line, ahead of a member the chain calls, for the heads that
call joins: `this`, `super`, a factory name, and a short identifier in a statement.

tsv keeps the call on the head's line, as it does for the same chain with no comment, and brings it
back there when the author wrote it on the next line:

```ts
this /* c */.a();
```

Prettier reads the comment as breaking the head off the call, however short the chain:

```ts
this /* c */
	.a();
```

## Reason

◆comment_preservation. The comment was written inline, so it stays inline and doesn't break the call
off its head, the rule [factory_comment](../factory_comment_prettier_divergence/) records for a
longer factory chain. Ahead of the same call, a comment the author gave a line of its own keeps that
line in both formatters: [merged_head_own_line_block_comment](../merged_head_own_line_block_comment/).

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation) and [conformance_prettier.md §Comment Position Philosophy](../../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
