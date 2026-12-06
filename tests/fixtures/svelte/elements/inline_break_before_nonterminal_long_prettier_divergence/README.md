# inline_break_before_nonterminal_long_prettier_divergence

The break-before rule (see `inline_break_before_wrap_long`) with a following
whitespace-separated sibling — i.e. the element is **not** at the tail of the fill. The `<a>`
is preceded by same-line text and followed by ` tail`; its content is too long to collapse, so
it breaks to a fresh line and lays out block-style. The terminal trailing text ` tail` hugs the
intact `</a>` (the existing terminal-hug behavior).

tsv: `<a>` starts a fresh line; the opening tag never dangles after a space.
Prettier: stable on `input`, but from the compact authoring (`unformatted_ours_compact.svelte`)
and the dangled one (`unformatted_ours_dangle.svelte`, `<a href="/a"⏎\t\t>content1 …</a⏎\t> tail`)
it keeps the opening tag at the end of the text line and opens the element there, its content
block-style beneath and ` tail` hugging the closing tag (`… word12 <a href="/a">⏎\t\tcontent1 …⏎\t</a> tail`) —
`prettier_variant_compact.svelte`, prettier-stable, which tsv normalizes to `input.svelte`. The
two forms differ only in where the opening tag sits; both fit within printWidth.

The boundary before `<a>` is inter-node whitespace (render-free under Svelte 5), so the break is
render-equivalent.

See [conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style)
and its [§Moving a run](../../../../../docs/conformance_prettier_svelte.md#moving-a-run-break-before-travel-and-welded-units).
