# factory_comment_prettier_divergence

A block comment between a factory call's short head and its first member (`Object /* comment */.keys(items)`) when the chain breaks.

tsv keeps the first call on the head's line, as it does for the same chain with no comment:

```ts
Object /* comment */.keys(items)
	.map((k) => k);
```

Prettier 3.10 reads the comment as breaking the factory head off the first call, printing `.keys(items)` on a line of its own below the comment:

```ts
Object /* comment */
	.keys(items)
	.map((k) => k);
```

## Reason

◆comment_preservation. The comment was written inline between the head and its member; tsv prints it where it was written and lets the chain take the layout it takes without it. A block comment inline does not need a line of its own, so it should not decide the chain's layout.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation) and [conformance_prettier.md §Comment Position Philosophy](../../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
