# jsdoc_cast_before_eq_prettier_divergence

A JSDoc block written between a declarator's name and its `=` (`var a /** @type {number} */ =
…`), ahead of a value that is itself a JSDoc cast. The block before the `=` is no cast — no
`(` follows it — and tsv keeps it where the author wrote it, trailing the name.

```ts
// tsv (input.svelte)
var a /** @type {number} */ = /** @type {string} */ (b.c);

// prettier
var a = /** @type {number} */ /** @type {string} */ (b.c);
```

Prettier moves the block across the `=` into the value, ahead of the value's own cast
comment, so two `@type` comments now stand in front of the one paren. tsv keeps prettier's
form as written too (`variant_moved_across_eq.svelte`, stable under both).

## Reason

◆comment_preservation. The block was written about the binding, and across the `=` it reads
as a second cast on the value: two `@type` tags now compete for one paren, and which one a
reader takes as the assertion is no longer evident from the text. TypeScript's JS checking
resolves the stack to the comment nearest the paren, so under `tsc --checkJs` both spellings
give `a` the type `string`; the move changes the comment's position and its apparent reading,
not the checked type. See
[conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and
[conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
(JSDoc block before a declarator's `=`).
