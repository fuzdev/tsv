# wrapped_chain_own_line_comment_prettier_divergence

An own-line `//` between the head of a wrapped chain value (`await x`, `!x`, `-x`, `typeof x`) and a
member the chain doesn't call.

tsv keeps the comment on its own line and the head on the `=` line, as it does for the unwrapped
chain:

```ts
v = await x
	// c
	.a.b();
```

Prettier carries the comment past the member, onto the head's line:

```ts
v = await x.a // c
	.b();
```

A call on a non-null callee ends prettier's member chain, so there it moves the comment to the front of
the wrapper's operand and breaks after the `=` (`await // c⏎x.a!()`). tsv keeps such a call in its
chain: [conformance_prettier_ts.md §TypeScript](../../../../../../docs/conformance_prettier_ts.md#typescript) (Non-null callee in a member chain).

## Reason

◆comment_preservation. The relocation is the one
[group_interior_member_line_comment](../../calls/chained/group_interior_member_line_comment_prettier_divergence/)
records, and a wrapper around the chain doesn't change it. Ahead of a member the chain does call, both
formatters keep the comment in place: [wrapped_chain_own_line_comment](../wrapped_chain_own_line_comment/).

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation) and [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
