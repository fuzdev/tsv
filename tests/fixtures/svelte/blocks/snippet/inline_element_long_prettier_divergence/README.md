# inline_element_long_prettier_divergence

A `{#snippet}` glued after text inside a component (`<A>text{#snippet name()}body{/snippet}</A>`),
across the print-width boundary.

tsv has **one form at every width**: the snippet is a declaration and takes its **own line**
([blocks/snippet/own_line](../own_line_prettier_divergence/)), so the component lays out
block-style — both tags intact, text and snippet on their own indented lines. Prettier instead
keys its layout on the compact spelling's width: it keeps the one-liner up to 100 chars, and from
101 lays the component out block-style with the snippet still glued to the text
(`<A>⏎\ttext{#snippet …}x{/snippet}⏎</A>`).

```svelte
<!-- tsv (one form, any width) -->
<A>
	text
	{#snippet aaaa…()}x{/snippet}
</A>
```

`unformatted_ours_compact.svelte` authors every case flat on one line, and
`prettier_variant_compact.svelte` is prettier's stable form of it — the cases up to 100 one-lined,
the wider ones block-style with the glued `text{#snippet …}` line; tsv normalizes both to `input`.
`unformatted_ours_dangle.svelte` is the dangled authoring of the wider cases (`…{/snippet}</A⏎>`,
and `<A href={x}⏎\t>…` once the opening tag also overflows); tsv normalizes it to `input` too. The
100/101 pairs pin exactly where **prettier's** form changes — tsv's does not.

## Reason

◆design_choice — the break between the text and the snippet is render-free (the snippet hoists
out of the fragment before the whitespace rules run), so the layout question is free and tsv
answers it with the declaration's own line — uniform at every width, render-safe under Svelte 5. See
[conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style).

Note: when the snippet *name* alone overshoots printWidth (it is unbreakable), the snippet's own
line overshoots regardless of layout; that body-drop convergence is folded into the deferred
trailing/between-text hug-convergence follow-up and is not covered here.

## Related

- [blocks/snippet/own_line](../own_line_prettier_divergence/) — the own-line rule itself, at
  short widths
- [blocks/if/inline_element_long_prettier_divergence](../../if/inline_element_long_prettier_divergence/)
  — the block-style layout inside an inline element for `{#if}`, which is **not** a declaration
  and keeps the width-keyed behavior
