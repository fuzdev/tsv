# prettier_ignore_after_paren_inert_prettier_divergence

A directive **trailing an opening paren** — a call's, a `new`'s, a function's parameter
list's — is **inert** in either spelling: a directive freezes what follows only when it is
alone on its line, so the comment stays on the paren line as an ordinary comment, the list
breaks below it, and the first item formats normally. A block directive with nothing after it
on its line answers as its `//` spelling does.

Prettier relocates the `//` spelling to its own line and freezes the first item; it glues the
block spelling onto the first argument (`f(/* prettier-ignore */ x + 1, b)`) and moves a
parameter list's ahead of the `(` (`output_prettier.svelte`).
`unformatted_ours_perturbed.svelte` perturbs the first items; only tsv normalizes it to
input. `variant_frozen.svelte` is the own-line form, where tsv freezes the first item too.

## Reason

Moving the directive onto a line of its own would arm a freeze the author's placement never
asked for, silently turning a formatted item verbatim on the next pass.

See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
