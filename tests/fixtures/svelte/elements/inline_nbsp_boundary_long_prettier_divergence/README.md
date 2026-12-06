# inline_nbsp_boundary_long_prettier_divergence

Pins how a non-breaking space interacts with the break-before rule. An `<code>` preceded by
same-line text overflows the line (a trailing `tex` tips it past printWidth), so tsv breaks at
the whitespace boundary before `<code>` and the element moves to a **fresh line**, collapsing
inline (`<code>.x</code>`). The NBSP (literal U+00A0 or `&nbsp;`) is content, not collapsible
whitespace, so it keeps `tex` glued to `</code>` on that line — it is never broken at.

The 100-char cases stay inline (control); the 101-char cases break before `<code>`. tsv breaks
at the whitespace boundary before the element and moves it whole to the next line; prettier
keeps the opening tag at the end of the text line and opens the element there
(`aaaa <code>⏎\t\t.x⏎\t</code> tex`) — the inline-element-at-line-end shape of
[§Moving a run](../../../../../docs/conformance_prettier_svelte.md#moving-a-run-break-before-travel-and-welded-units),
where tsv's form is render-equal and one line shorter. `prettier_variant_compact.svelte` pins
prettier's stable form of the compact authoring `unformatted_ours_compact.svelte`; tsv normalizes
both to `input.svelte`, as it does the dangled authoring `unformatted_ours_dangle.svelte`
(`<code>.x</code⏎\t> tex`, the opening tag on the text line and the closing `>` dangled).

The boundary before `<code>` is inter-node whitespace (render-free under Svelte 5); the NBSP is
render-significant content and is never split — so the break is render-equivalent.

See [conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style)
and [§Moving a run: break-before, travel, and welded units](../../../../../docs/conformance_prettier_svelte.md#moving-a-run-break-before-travel-and-welded-units).
