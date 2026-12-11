# mapped_open_brace_comment_prettier_divergence

A `//` on a mapped type's **opening `{` line** stays on that line, as it does at the type
literal and the interface body. A directive there (either spelling) is an ordinary comment —
it shares its line with the brace, so it is **inert** and the `[K in T]: V` signature formats
normally.

Prettier relocates a plain `//` to its own line (`output_prettier.svelte`), but keeps a
directive on the `{` line and freezes the signature anyway —
`divergent_variant_perturbed.svelte` is that form, stable under prettier, which tsv
normalizes. `unformatted_ours_perturbed.svelte` perturbs the signatures; only tsv normalizes
it to input. `variant_frozen.svelte` is the own-line form, which both tools keep and where
both freeze the signature.

## Reason

A directive freezes what follows only when it is alone on its line; relocating it there would
arm a freeze the author's placement never asked for.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
and [conformance_prettier_ignore.md §Format-ignore directive](../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
