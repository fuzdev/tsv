# operator_iterable_trailing_comment_svelte_prettier_divergence

A comment trailing an `{#each}` iterable that is an operator expression, ahead of the
binding's `as`, attaches to the whole iterable in tsv's AST, where canonical attaches it to
the operator's right operand — and is kept by tsv's formatter where prettier drops it.

tsv: `{#each a ?? b /* c */ as item}` (preserved; the comment trails the `LogicalExpression`)
Prettier: `{#each a ?? b as item}` (comment dropped)

## Svelte divergence (parser)

Under `lang="ts"` canonical parses the whole head as one expression, the binding's `as`
included, and `as` binds tighter than `??`: `a ?? b /* c */ as item` is
`a ?? (b /* c */ as item)` to acorn-typescript, whose comment walk gives the comment to the
assertion's operand, `b`. The unwind then replaces the assertion with that operand and keeps
the attachment, so canonical's iterable carries it on `right.trailingComments`. tsv reads
the iterable up to the separator and attaches the comment to the node it trails there, the
iterable itself. The second cell is the same shape behind an assertion the expression goes
on past; its `unformatted_ours_no_parens` variant spells it bare
(`xs as number[] ?? [] /* c */ as item`), which tsv reads the same way and normalizes to the
input. The third cell is the null control: `+` binds tighter than `as`, so the assertion's
operand is the whole iterable to canonical too, and both attach the comment to the
`BinaryExpression`. The distinct-comment set is identical, and the formatter, which locates
comments by position, is unaffected. See
[conformance_svelte.md §Comment Attachment Differences](../../../../../../docs/conformance_svelte.md#comment-attachment-differences).

## Prettier divergence (formatter)

User comments are valuable and shouldn't be silently removed; they are syntactically valid
here. prettier-plugin-svelte drops a comment between a TypeScript `{#each}` iterable and the
binding's `as` in all three cells. See
[conformance_prettier_svelte.md §Svelte: each-head comments under `lang="ts"`](../../../../../../docs/conformance_prettier_svelte.md#svelte-each-head-comments-under-langts)
and [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).

## Related

- [type_assertion_comment](../type_assertion_comment_svelte_prettier_divergence/) — the chained-`as` head's comments
- [type_assertion_operator_tail](../type_assertion_operator_tail/) — the comment-free heads whose expression goes on past an assertion
