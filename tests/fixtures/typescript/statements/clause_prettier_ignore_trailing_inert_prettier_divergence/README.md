# clause_prettier_ignore_trailing_inert_prettier_divergence

A directive trailing a clause that another clause of the same statement follows — an `if`'s
consequent before its `else`, a `do` body before its `while`, a `try` or `catch` block before the next
clause — is **inert**. A trailing directive freezes the outermost statement of its statement list that
ends on its line, and here the statement has not ended.

Prettier decides by comment attachment, and each clause attaches differently: it freezes a braceless
consequent and drops it below the head, freezes the whole `if` after a block consequent, freezes a
`do` body and moves the comment past a block one's `while (…);`, and moves the comment into the next
`try` clause, where it freezes that clause's first statement (`output_prettier.svelte`;
`divergent_variant_frozen.svelte` is its form of `unformatted_ours_spaces.svelte`).

The last cases are the control: a directive trailing the last clause freezes the whole statement in
both formatters, so a ladder with a directive on every line is frozen whole.

## Reason

One placement means one thing. A directive alone on the line above a consequent or a body freezes
that clause.

See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
