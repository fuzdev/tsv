# inline_break_before_component_long_prettier_divergence

Component parity for the break-before rule (see `inline_break_before_wrap_long` for the HTML
inline-element case). An inline component preceded by same-line text starts on a **fresh
line** rather than dangling its opening tag at the end of the text line; on its fresh line it
collapses back inline when it fits, else lays out block-style (both tags intact, content on
its own indented line). Output is byte-identical in shape to the HTML inline-element fixture —
the break-before fold is element-type agnostic.

tsv: opening tag never dangles after a space — the component moves to its own line.
Prettier: stable on `input`, but from the compact authoring (`unformatted_ours_compact.svelte`)
and the dangled one (`unformatted_ours_dangle.svelte`, `<Comp href="/a/b"⏎\t\t>content</Comp⏎\t>.`)
it keeps the opening tag at the end of the text line and opens the component there, its content
block-style beneath (`… word12 <Comp href="/a/b">⏎\t\tcontent⏎\t</Comp>.`) —
`prettier_variant_compact.svelte`, prettier-stable, which tsv normalizes to `input.svelte`. Both
forms fit within printWidth and render the same; tsv's moves the intact component, which then
collapses inline where it fits.

## Reason

Design choice, render-free under Svelte 5 (the whitespace boundary before the component
collapses to one space at compile, so the break is render-equivalent).
See [conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style)
and its [§Moving a run](../../../../../docs/conformance_prettier_svelte.md#moving-a-run-break-before-travel-and-welded-units).
