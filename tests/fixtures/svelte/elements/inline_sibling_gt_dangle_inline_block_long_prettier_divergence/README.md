# inline_sibling_gt_dangle_inline_block_long_prettier_divergence

A wide inline element glued to a **short** block (`<span …>text</span>{#if cond}…{/if}`) whose
hugged line overflows print width. The block stays inline, so tsv dangles the element's closing
`>` onto the block-head line (`</span⏎>{#if cond}…`) — the same sibling-`>` dangle an expanding
block takes ([inline_sibling_gt_dangle](../inline_sibling_gt_dangle_prettier_divergence/)), here
with nothing expanding. The control at exactly 100 keeps the `>` hugged.

Prettier keeps the closing tag whole and opens the element's content onto its own line instead
(`<span …>⏎\t\ttext⏎\t</span>{#if cond}…`, `output_prettier.svelte`). The two render the same
page — the content-edge whitespace prettier adds is trimmed at compile, and the dangle's whitespace
sits inside an end tag — and tsv's form is two lines shorter.

## Reason

◆design_choice — Prettier opens the element's content onto lines of its own; tsv dangles the closing
`>` onto the block's line and keeps the content inline (`</span⏎>{#if c}text{/if}`). Both render the
same page — the content edges prettier breaks are trimmed at compile, and the dangle's whitespace
sits inside an end tag — and tsv's form is two lines shorter and keeps a short element whole, so tsv
keeps it; prettier's form is the one tsv itself takes once the dangle line no longer fits. See
[conformance_prettier_svelte.md §Where a content-boundary dangle survives](../../../../../docs/conformance_prettier_svelte.md#where-a-content-boundary-dangle-survives).
