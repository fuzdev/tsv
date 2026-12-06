# jsdoc_type_cast_leading_run_break_prettier_divergence

A block comment glued ahead of a JSDoc cast (`/* c */ /** @type {A} */ (b)`), in statement,
value and call-argument position. tsv keeps the run where the author wrote it, ahead of the
cast, and reads the cast's separator from what follows its own `*/`.

Prettier agrees at statement position, and moves the leading block out of the value
elsewhere:

```ts
// tsv (input.svelte)
const a4 = /* c3 */ /** @type {A} */ (b4);
fn(/* c5 */ /** @type {A} */ (b7));

// prettier
const a4 /* c3 */ = /** @type {A} */ (b4);
fn /* c5 */(/** @type {A} */ (b7));
```

In a declarator the block crosses the `=` to trail the name; in a call it leaves the
argument list to trail the callee. tsv keeps the declarator form as written and moves the
callee's trailing block back inside the parens, so prettier's output normalizes to a third
form under tsv.

## Reason

◆comment_preservation. The block was written in the value, ahead of the cast it sits beside;
prettier hands it to the binding or the callee. See
[conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and
[conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
(Block glued ahead of a JSDoc cast in a value or an argument).
