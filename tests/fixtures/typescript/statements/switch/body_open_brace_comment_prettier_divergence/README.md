# body_open_brace_comment_prettier_divergence

A `//` on a switch body's **opening `{` line** stays on that line, as it does at every
block, class, interface, enum and namespace body: the `{` line is the author's, and a
`//` there trails the brace. A directive there (either spelling) is an ordinary comment —
it shares its line with the brace, so it is **inert** and the first case formats normally.

Prettier moves the comment back across the `)` into the discriminant's parens
(`switch (⏎↹x // c⏎) {`, `switch (x /* prettier-ignore */) {`), re-binding it to the
discriminant (`output_prettier.svelte`). `unformatted_ours_perturbed.svelte` perturbs the
first cases; only tsv normalizes it to input. `variant_frozen.svelte` is the own-line form,
which both tools keep and where both freeze the first case.

## Reason

Relocating the comment onto a line of its own would arm a directive the author's placement
never asked for — inert on the pass that moved it, freezing the first case on every pass
after.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
and [conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
