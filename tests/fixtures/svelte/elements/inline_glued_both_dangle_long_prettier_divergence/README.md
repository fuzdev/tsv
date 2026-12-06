# inline_glued_both_dangle_long_prettier_divergence

An inline element glued to text on **both** sides (`ffff<span>x</span>bbbb`) on a line that
overflows print width. Neither glued boundary may break — each would inject a rendered space — so
tsv breaks inside the closing tag and dangles its `>` onto the following text's line
(`<span>x</span⏎>bbbb`). The content stays inline while that dangle line still fits; one wider and
the element lays out block-style instead
([inline_glued_before_long](../inline_glued_before_long_prettier_divergence/)).

Prettier keeps the tag closed and opens the element's **content** instead
(`ffff<span>⏎\t\tx⏎\t</span>bbbb`, `output_prettier.svelte`) — its block-style layout applied to
the glued element. Both forms render the same page: the content-edge whitespace prettier adds is
trimmed at compile, and the dangle's whitespace sits inside an end tag. tsv's form is two lines
shorter. tsv normalizes the one-line authoring (`unformatted_ours_compact.svelte`) to the dangle;
prettier takes it to its own form.

## Reason

◆design_choice — Prettier opens the element's content onto lines of its own
(`ffff<span>⏎\t\tx⏎\t</span>bbbb`); tsv dangles the closing `>` onto the following text's line and
keeps the content inline (`ffff<span>x</span⏎\t>bbbb`). Both render the same page — the content
edges prettier breaks are trimmed at compile, and the dangle's whitespace sits inside an end tag —
and tsv's form is two lines shorter and keeps a short element whole, so tsv keeps it; prettier's
form is the one tsv itself takes once the dangle line no longer fits. See
[conformance_prettier_svelte.md §Where a content-boundary dangle survives](../../../../../docs/conformance_prettier_svelte.md#where-a-content-boundary-dangle-survives).
