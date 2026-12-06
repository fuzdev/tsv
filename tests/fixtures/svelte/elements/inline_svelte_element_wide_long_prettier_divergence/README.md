# inline_svelte_element_wide_long_prettier_divergence

The special-element counterpart of `inline_component_wide_long`: a wide inline
`<svelte:element>` whose opening tag is too wide to share a line with the preceding text.
tsv drops the whole element to its own line and keeps the preceding word (`and`) hugged on
the text line. Prettier instead keeps the opening tag on the text line (101+ columns) and opens
the element there: its attributes wrap and its content goes block-style
(`and <svelte:element⏎\t\tthis={tag}⏎\t\tclass="…"⏎\t>⏎\t\tcontent⏎\t</svelte:element> tail1`).

tsv: word stays hugged, the whole element moves to its own line (each line ≤100)
Prettier: keeps `and <svelte:element` on the text line and breaks the element internally —
see `prettier_variant_compact.svelte` (prettier's stable form of the compact authoring, which
tsv normalizes back to `input.svelte`). `unformatted_ours_compact.svelte` is that one-line
authoring, and `unformatted_ours_attrs_hug.svelte` the dangled one (attributes wrapped, content
hugged, the closing `>` dangled before the tail); tsv normalizes both to `input.svelte`. Prettier keeps `input.svelte` as written.

This pins that the flow boundary applies to **special elements** (`<svelte:element>`,
`<svelte:component>`, …), not only HTML inline elements (`inline_element_wide_long`) and
components (`inline_component_wide_long`) — the shape is the same across all three.

## Reason

Print width. tsv treats printWidth as a hard limit and keeps the element intact rather than
opening it at the end of the text line, so an over-wide element goes to its own line. The boundary
before the element is a collapsible space, so the word before it stays on the text line.
See [conformance_prettier_svelte.md §Svelte: Elements (Wide inline child own-line)](../../../../../docs/conformance_prettier_svelte.md#svelte-elements)
and [§Moving a run: break-before, travel, and welded units](../../../../../docs/conformance_prettier_svelte.md#moving-a-run-break-before-travel-and-welded-units).
