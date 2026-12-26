# merged_head_own_line_block_comment_prettier_divergence

A block comment on a line of its own, ahead of a member the chain calls, in the three places Prettier
moves it: a private member (`#p`), a JSDoc cast (`/** @type {T} */`, `/** @satisfies {T} */`), and a
non-null callee (`.a!()`).

tsv keeps the comment on its line, as it does ahead of any other member:

```ts
this
	/* c */
	.#p();

this
	/** @type {T} */
	.a();

this
	/* c */
	.a!();
```

Prettier moves it onto the head's line, behind the `.`, or ahead of the whole chain:

```ts
this /* c */
	.#p();

this./** @type {T} */ a();

/* c */
this.a!();
```

## Reason

◆comment_preservation. Ahead of any other member, both formatters keep the comment on its line:
[merged_head_own_line_block_comment](../merged_head_own_line_block_comment/). None of the three is a
reason to move it.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation) and [conformance_prettier.md §Comment Position Philosophy](../../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
