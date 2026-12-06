# inline_break_before_wrap_long_prettier_divergence

An inline element preceded by same-line inline content that must wrap starts on a **fresh
line**. tsv breaks at the whitespace boundary before the element rather than dangling its
opening tag at the end of the text line. On its fresh line the element then lays out like
any other: it collapses back inline when it fits, else goes block-style (both tags intact,
content on its own indented line) or wraps its attributes.

Cases (in order):

1. **Fits at exactly 100** — element stays inline on the text line, no break (control).
2. **101** — one char longer, so the element breaks to a fresh line and collapses there.
3. **Last child** — no trailing content; same fresh-line collapse.
4. **Content too long to collapse** — break before, then block-style.
5. **Opening tag over 100** — break before, then attributes wrap from the fresh line.

tsv: the opening tag never dangles after a space — the element (with any glued prefix)
moves to its own line, every line ≤100.

Prettier: stable on `input`, but never moves the element itself. From the compact authoring
(`unformatted_ours_compact.svelte`) and the dangled one (`unformatted_ours_dangle.svelte`, the
`</a⏎>` and `<a href="/a"⏎\t\t>` delimiters dangled) it keeps the opening tag at the end of the
text line and opens the element there — content block-style beneath
(`… abc <a href="/a/b">⏎\t\tcontent⏎\t</a>.`), and in case 5 the attributes wrapped from a bare
`<a` at the line end — `prettier_variant_compact.svelte`, prettier-stable, which tsv normalizes
to `input.svelte`. Both forms fit within printWidth and render the same; tsv's moves the intact
element, which then collapses inline where it fits (cases 2 and 3, fewer lines).

## Reason

Design choice, render-free under Svelte 5. The whitespace boundary before an inline element
is inter-node whitespace that collapses to a single space at compile, so turning it into a
line break is render-equivalent (confirmed by `ast_diff --render`). tsv treats a wrapping
inline element uniformly with block elements — it starts a fresh line rather than leaving an
opening tag stranded at the end of the preceding text line — where prettier lets the
authored boundary decide and opens the element at the end of the text line.
See [conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style)
and its [§Moving a run](../../../../../docs/conformance_prettier_svelte.md#moving-a-run-break-before-travel-and-welded-units).
