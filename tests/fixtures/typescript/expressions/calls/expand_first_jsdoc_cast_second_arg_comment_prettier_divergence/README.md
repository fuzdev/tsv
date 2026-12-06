# expand_first_jsdoc_cast_second_arg_comment_prettier_divergence

A block comment between an expand-first call's callback and a JSDoc-cast second argument (`foo(() => {…}, /* c */ /** @type {T} */ ({}))`).

Prettier attaches the comment to the callback as a trailing comment, since the cast's own annotation stands between it and the `(`. `shouldExpandFirstArg` refuses a first argument that has a comment, so every argument breaks out, with the comment printed behind the callback's `}`:

```js
// prettier
foo(
	() => {
		doThing();
	} /* c */,
	/** @type {T} */ ({})
);

// tsv
foo(
	() => {
		doThing();
	},
	/* c */ /** @type {T} */ ({})
);
```

tsv adopts the layout, breaking every argument out, and keeps the comment where it was written, after the `,` and ahead of the cast. The control case is a bare second argument, where the comment leads it in both formatters and the hug stays.

Prettier is not stable on tsv's form: a comment on the line below the callback reads as the cast's leading comment, so its first pass hugs the callback (`output_prettier.svelte`) and its second pass breaks the arguments out with the comment behind the `}`. `audit_signature.txt` pins the chain.

## Reason

◆comment_preservation. The comment was written after the comma, ahead of the cast. Moving it behind the callback's `}` changes which argument it reads as belonging to.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation) and [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
