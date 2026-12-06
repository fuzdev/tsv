# member_expr_break_order_long_prettier_divergence

The wide companion of `member_expr_break_order`: the content is wide enough that even block-style it
wraps, so tsv hard-limits printWidth — the member expression wraps at `.cccc` and the `{#if}` body
drops to its own line — while prettier, from the compact authoring, keeps the `{#if}` welded to its
body and tolerates a 104-column line
(`.cccc}{#if xxxx….y.z}&nbsp;{d}{/if}`, `prettier_variant_compact.svelte`).

Both formatters lay out the inline elements' wrapping content **block-style** — both tags stay
intact and the content moves to its own indented line(s). Content-boundary whitespace is
render-free under Svelte 5 (start/end-of-content whitespace is trimmed at compile), so the injected
block-style boundaries are render-equivalent.

- `unformatted_ours_compact.svelte` — everything on one line. tsv normalizes it to `input.svelte`;
  prettier to `prettier_variant_compact.svelte`.
- `prettier_variant_compact.svelte` — prettier's form of the compact authoring: `input.svelte` but
  for the `{#if}` kept on one over-width line. Prettier-stable; tsv normalizes it to
  `input.svelte`.
- `unformatted_ours_dangle.svelte` — the dangled authoring (`<td⏎\t\t\t\t\t><a href={u}⏎…</a⏎…></td⏎>`).
  tsv normalizes it to `input.svelte`; prettier does not.

Prettier keeps `input.svelte` as written.

See [conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style).
