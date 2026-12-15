# inline_sibling_terminal_tail_long_prettier_divergence

tsv: the second of two inline siblings stays on its line whenever the element itself fits there.
The text that ends the run flows after it and wraps on its own, so every spelling of the two
boundaries reaches one form. Prettier: keeps the sibling in place too, but lets the first text line
run one word past print width, and holds a separate stable form for each authored newline.

## Reason

An element after a sibling carries its own boundary: does **the element** fit on this line? The text
after it carries another: does the next word fit? Measuring the text together with the element
answers the first question with the second one's width, and moves a short element to a new line it
did not need. A run whose text is glued to the element (`<span>inline2</span>, text1 …`) or is
followed by a further sibling already measures the element alone, so a spaced text that ends the run
does as well.

The boundary between two elements (or a tag and an element) is ordinary whitespace that renders as
one space however it is spelled. It carries no authorship, unlike a comment's line
([inline_sibling_drop_tail_flow_long](../inline_sibling_drop_tail_flow_long_prettier_divergence/)).

## Cases

- **two elements / a tag and an element / three elements / after a text / in an inline element** —
  the last sibling stays packed and the text wraps after it.
- **100** — the second element ends exactly at print width, so it stays and the text takes the next
  line.
- **101** — one character more: the element moves to its own line and the text flows after it.

`output_prettier` packs the siblings the same way and differs only in the over-width word.
`prettier_variant_tail_newline` and `prettier_variant_own_lines` author a newline before the text and
at every boundary; prettier keeps both, tsv joins them. `unformatted_ours_one_line` is each run on
one line, which prettier takes to `prettier_variant_one_line`.

See
[conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style)
and, for the over-width word,
[conformance_prettier.md §Print Width Philosophy](../../../../../docs/conformance_prettier.md#print-width-philosophy).
