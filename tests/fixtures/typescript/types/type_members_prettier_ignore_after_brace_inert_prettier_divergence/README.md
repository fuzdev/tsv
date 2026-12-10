# type_members_prettier_ignore_after_brace_inert_prettier_divergence

A directive **trailing the opening brace** of a type literal or interface body
is **inert**: a directive freezes what follows only when it is alone on its line, so the
comment stays on the brace line as an ordinary comment and the first member
formats normally. The block spelling (`type M = { /* prettier-ignore */`, the
first member below it) answers the same: the type literal keeps a block on its
`{` line when the author expanded it.

Prettier honors the placement — it relocates the brace-trailing directive to
its own line and freezes the first member (`output_prettier.svelte`).
`unformatted_ours_perturbed.svelte` perturbs the first members; only tsv
normalizes it to input — prettier turns it into `variant_frozen.svelte`, the
own-line frozen form that is stable under **both** tools (own-line is a
placement tsv honors).

## Reason

A directive freezes the construct that follows it only when it is alone
on its line — an author who wants the
freeze writes the directive on its own line, where both tools agree.

See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
