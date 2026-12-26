# const_member_only_chain_own_line_comment_prettier_divergence

An own-line `//` past which a member chain calls nothing, as a `{@const}` value: a chain with no call,
or one past its last call.

tsv keeps the comment in the gap it was written in and breaks the chain there. A chain with no call,
and one under a wrapper, hangs under the `=`:

```svelte
{@const v =
	x
		// c
		.a
		.b}
```

An unwrapped chain that holds a call stays on the `=` line:

```svelte
{@const v = f(k)
	// c
	.a}
```

Prettier moves the comment to the front of the value, or of the wrapper's operand:

```svelte
{@const v =
	// c
	x.a.b}
```

## Reason

◆comment_preservation, the rule
[member_only_interior_line_comment](../../../../typescript/expressions/calls/chained/member_only_interior_line_comment_prettier_divergence/)
records for a script's chain. Ahead of a call, both formatters keep the comment in place, and the chain
stays on the `=` line:
[const_chain_own_line_comment](../const_chain_own_line_comment/).

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation) and [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
