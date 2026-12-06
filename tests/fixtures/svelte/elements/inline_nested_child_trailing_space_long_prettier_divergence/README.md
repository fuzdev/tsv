# inline_nested_child_trailing_space_long_prettier_divergence

An inline `<span>` wraps a wide inline child `<span>` (its open tag overflows print width) plus
trailing text. Under block-style both tags stay intact and the content goes on its own indented
lines (no dangle). The trailing text's boundary is **layout-keyed** — the child renders multiline,
so each spelling is a fixed point:

- **`input.svelte`** (space boundary) — the hugged form, matching the `_trailing_space` name and
  the terminal sibling `inline_wide_content_trailing_long`.
- **`variant_ownline.svelte`** (newline boundary) — **dual-stable**: both formatters keep the text
  on its own line (the layout-keyed preserve).

Prettier takes the same forms: the compact authoring (`unformatted_compact`, the content on one
line) and the dangled authoring (`unformatted_dangle`, the tag delimiters dangled into a pyramid)
normalize to `input.svelte` under both formatters, and `variant_ownline` is stable under both. No
cell of this fixture diverges from prettier.

## Reason

No layout diverges: both formatters lay the nested child + trailing text out block-style, and the
tail boundary beside the multiline-rendering child is layout-keyed under both — the space spelling
hugs, the newline spelling keeps its line — the same rule the terminal sibling
`inline_wide_content_trailing_long` follows, reached here through a different render branch (the
wide child is itself multiline). The `_prettier_divergence` suffix is kept only for
`variant_ownline.svelte`, the dual-stable newline authoring, which a `variant_*` file requires. See
[conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style).
