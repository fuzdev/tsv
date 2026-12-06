# member_expr_break_prettier_divergence

A member expression as inline content of an `<a>` deep in a table, inside an `{#each}` body. Both
formatters lay out the inline elements' wrapping content **block-style** — both tags stay intact
and the content moves to its own indented line(s), collapsing to `<tag>content</tag>` when it
fits — so the member expression stays unbroken on its own line in both cases. Content-boundary
whitespace is render-free under Svelte 5 (start/end-of-content whitespace is trimmed at compile),
so the injected block-style boundaries are render-equivalent.

What diverges is the `{#each}` body from the compact authoring: prettier keeps the block welded to
its body (`{#each items as item}<tr>` … `</tr>{/each}`), where tsv puts the body on its own lines.

- `unformatted_ours_compact.svelte` — everything on one line. tsv normalizes it to `input.svelte`;
  prettier to `prettier_variant_compact.svelte`.
- `prettier_variant_compact.svelte` — prettier's form of the compact authoring: `input.svelte` but
  for the `{#each}` body welded to the block's head and close. Prettier-stable; tsv normalizes it
  to `input.svelte`.
- `unformatted_ours_dangle.svelte` — the dangled authoring (`<tbody⏎\t\t\t\t>{#each items as item}<tr⏎…`),
  the 101 case's member expression broken at `.eeeeee`. tsv normalizes it to `input.svelte`;
  prettier does not.

Prettier keeps `input.svelte` as written. The two cases sit at the 100/101 boundary of the dangled
inline form, which no longer decides either formatter's layout: both cases print the same shape.

See [conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style).
