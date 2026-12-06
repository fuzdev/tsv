# body_inline_content_prettier_divergence

A `{#snippet}` whose **body** is inline content (a `<span>`). When the body fits it stays flush on
the snippet line (`{#snippet badge()}<span>New</span>{/snippet}`); when it overflows, the body lays
out **block-style** — both tags intact, content on its own indented line, exactly like an inline
element elsewhere:

```
{#snippet row()}
	<span>
		…long inline content…
	</span>
{/snippet}
```

This is the snippet-body counterpart to `elements/inline_content_text_wrap` — the same block-style
content layout, here hosted inside a snippet block. Prettier lays out the `<span>`'s content
block-style too, but **hugs** the element to the snippet braces (`{#snippet row()}<span>⏎…⏎\t</span>{/snippet}`,
`prettier_variant_compact`, its stable form of the single-line authoring); tsv drops the whole body
to its own line, as it does for any block body that breaks. The `unformatted_ours_compact`
(single-line authoring), `unformatted_ours_dangle` (the dangled authoring,
`<span⏎\t\t>…</span⏎\t>` hugging the snippet braces) and `prettier_variant_compact` all normalize
to `input.svelte` under tsv in one pass. ◆design_choice

See [conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style)
and [§Svelte: Blocks](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks).
