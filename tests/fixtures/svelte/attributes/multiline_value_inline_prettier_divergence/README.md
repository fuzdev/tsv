# multiline_value_inline_prettier_divergence

An inline `<span>` preceded by same-line text, whose attribute value contains a literal
newline (`data-attr="a,⏎  b"`) that forces the opening tag to wrap. tsv breaks at the
whitespace boundary before the `<span>` so it starts a **fresh line** rather than leaving
its opening tag at the end of the `text` line. This is the break-before rule triggered by a
forced-multiline *attribute* rather than by width.

tsv: `text` on its own line, `<span` starts the next line and wraps its attributes.
Prettier: keeps `text <span` on one line and wraps the attributes from there; its content and
closing tag lay out block-style as tsv's do. The `unformatted_ours_compact` variant is a compact
authoring and `unformatted_ours_dangle` the dangled authoring (`inline</span⏎\t> text`); tsv
normalizes both to `input.svelte`. `prettier_variant_compact` pins prettier's stable form, which
tsv also normalizes to input.

The boundary before the `<span>` is inter-node whitespace (render-free under Svelte 5), so the
break is render-equivalent. ◆design_choice

See [conformance_prettier_svelte.md §Moving a run: break-before, travel, and welded units](../../../../../docs/conformance_prettier_svelte.md#moving-a-run-break-before-travel-and-welded-units)
and [§Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style).
