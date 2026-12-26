# wrapped_member_only_chain_own_line_comment_prettier_divergence

An own-line comment in a member chain with no call, as an assigned value under a wrapper (`await x`,
`!x`).

tsv keeps the comment in the gap it was written in, breaks the chain there and hangs the wrapped
chain under the `=` (an unwrapped one stays on the `=` line):

```ts
v =
	await x
		// c
		.a
		.b;
```

Prettier moves the comment to the front of the wrapper's operand, and an unwrapped chain's comment
to the front of the value:

```ts
v =
	await // c
	x.a.b;
```

## Reason

◆comment_preservation, the rule
[member_only_interior_line_comment](../../calls/chained/member_only_interior_line_comment_prettier_divergence/)
records for an unwrapped chain. A member past the last call of a chain reads the same way
(`await f()⏎// c⏎.a`). Ahead of a call, the chain stays on the `=` line under a wrapper too:
[wrapped_chain_own_line_comment](../wrapped_chain_own_line_comment/).

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation) and [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
