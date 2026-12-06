# block_body_drop_nested_siblings_prettier_divergence

The uniform body-drop shown **embedded in realistic nested context with inline
elements around it** — assurance that it reads correctly in real templates, not just
in isolation.

- **Breadcrumb shape** — an `{#each}` whose breakable `<a>` body follows an inline
  `<a>Home</a>` sibling (the exact shape that was 2-pass non-idempotent in
  `fuz_ui/src/lib/Breadcrumb.svelte` before the breakable-hug path was removed). tsv
  **dangles the `</a>` closing `>`** onto its own line (axis-3 sibling-`>` dangle) and
  drops the body to its own line.
- **Nested if/else** — both `{#if}`/`{:else}` branch bodies drop, two inline `<span>`
  wrappers deep, with a `<span class="label">` sibling alongside. The block is the sole
  content of its `<span class="value">` wrapper, which lays it out block-style.

Prettier keeps the `</a>{#each}` boundary hugged with the body on its own line
(`output_prettier.svelte`). From the compact one-liner (`unformatted_ours_compact.svelte`)
and the dangled authoring (`unformatted_ours_inline.svelte`) it keeps every body hugged to
its block delimiters and breaks the element internally instead — attributes wrapped, content
on its own lines (`divergent_variant_compact.svelte`). tsv normalizes `output_prettier.svelte`
and both authorings back to `input.svelte` in one pass; prettier's own form it lays out with
the bodies dropped but keeps the elements' authored own-line content, a third stable form.

## Reason

tsv expands a wrapped/overflowing block's body uniformly across all block heads, body
shapes, and contexts (one-pass `conditional_group`, no breakable special-case), which
keeps the layout idempotent — including the breadcrumb shape where the breakable
element is not the first body node. See
[conformance_prettier_svelte.md §Svelte: Blocks](../../../../../docs/conformance_prettier_svelte.md#svelte-blocks).

## Related

- [if/element_body_long](../../blocks/if/element_body_long_prettier_divergence/) — the same drop, standalone
- [elements/inline_component_else_body_long](../inline_component_else_body_long_prettier_divergence/) — breakable element in `{:else}`
- [if/element_body_deep_nested](../../blocks/if/element_body_deep_nested_prettier_divergence/) — the same drop, deeply nested (dropped element re-wraps)
