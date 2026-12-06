# global_glued_both_sides_head_dangle_bound_long_prettier_divergence

A `<svelte:head>` with content, glued to text on both sides
(`text1<svelte:head>…</svelte:head>text3`), at the widest that still takes the dangle: the dangle
line is exactly 100 wide, and one character more lays the content out block-style
([global_glued_both_sides_wide_long](../global_glued_both_sides_wide_long_prettier_divergence/)).
Neither glued boundary may break, so tsv dangles the closing tag's `>` onto the following text's
line (`</svelte:head⏎>text3`) and keeps the content inline — the sibling-`>` dangle of a glued
inline element.

Prettier keeps the closing tag whole and lays the content out on its own line instead
(`text1<svelte:head>⏎\t<title>…⏎</svelte:head>text3`, `output_prettier.svelte`). tsv holds that
form stable too — it is the block-style layout, whose content-edge whitespace is trimmed at
compile — so the two render the same page; tsv's is two lines shorter. `variant_block_style.svelte`
is a copy of prettier's form that pins the hold: both formatters keep it, so tsv has two fixed
points here and only prettier rewrites the other's form.

## Reason

◆design_choice ◆stable_quirk — tsv's dangle is the shorter of two render-equal forms; and since
tsv also holds prettier's block-style form as written, the document has two tsv fixed points, one
per authoring. See
[conformance_prettier_svelte.md §Where a content-boundary dangle survives](../../../../../docs/conformance_prettier_svelte.md#where-a-content-boundary-dangle-survives).
