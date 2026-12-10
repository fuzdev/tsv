# prettier_ignore_after_brace_inert_prettier_divergence

A directive **trailing the opening brace** of an object literal is **inert**:
a directive freezes what follows only when it is alone on its line, so the comment stays
on the brace line as an ordinary comment and the first member formats normally — in both spellings, `{ // prettier-ignore` and
`{ /* prettier-ignore */` with the first member below it.

Prettier honors the placement — it relocates the brace-trailing directive to
its own line and freezes the first member (`output_prettier.svelte`).
`unformatted_ours_perturbed.svelte` perturbs the first member; only tsv
normalizes it to input — prettier turns it into `variant_frozen.svelte`, the
own-line frozen form that is stable under **both** tools (own-line is a
placement tsv honors).

## Reason

A directive freezes the construct that follows it only when it is alone
on its line — an author who wants the
freeze writes the directive on its own line, where both tools agree.

See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
