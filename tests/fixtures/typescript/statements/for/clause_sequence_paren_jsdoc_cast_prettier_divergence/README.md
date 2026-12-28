# clause_sequence_paren_jsdoc_cast_prettier_divergence

A `/** @type {A} */` comment in a pair the author wrote around the first operand of a
**`for`-header** value that is a **sequence**, with a line comment after its last operand
(`for (let i = ((/** @type {A} */⏎a), b // c1⏎); ;)`).

TypeScript reads that comment as a type cast of the pair directly behind it, in a JS file. Inside
the operand's pair it stands ahead of `a`, no pair, so it casts nothing.

- **tsv** keeps it inside the sequence's pair, against the operand. Where the operand prints a
  pair of its own (`(a = b)`, a nested sequence) it stays inside that one.
- **Prettier** moves it ahead of a pair it prints: the sequence's (`/** @type {A} */ (a, b)`), or
  the operand's own (`/** @type {A} */ (a = b)`). Either is a cast that the input doesn't have. It
  also widens a real cast of the operand (`/** @type {A} */ (a)`) to the whole sequence.

Any other comment there leads the pair
([clause_sequence_paren_leading_comment](../clause_sequence_paren_leading_comment_prettier_divergence/)).

See [conformance_prettier_ts_comments.md §JSDoc / paren semantics](../../../../../../docs/conformance_prettier_ts_comments.md#jsdoc--paren-semantics)
and [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
