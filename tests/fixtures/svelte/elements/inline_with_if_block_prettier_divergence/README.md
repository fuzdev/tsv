# inline_with_if_block_prettier_divergence

tsv lays out this inline element's wrapping content **block-style** — both tags stay intact and the
content moves to its own indented line(s), collapsing to `<tag>content</tag>` when it fits.
Prettier takes the same layout, so the compact authoring (`unformatted_compact.svelte`) and the
dangled one (`unformatted_dangle.svelte`, `<tag⏎\t>content</tag⏎>`) normalize to `input.svelte`
under both formatters. Content-boundary whitespace is render-free under Svelte 5
(start/end-of-content whitespace is trimmed at compile), so the injected block-style boundaries
are render-equivalent.

What still diverges is the if-body's section boundaries. `unformatted_ours_spaces.svelte` authors
them with spaces (`{#if cond} text {/if}`) — render-free, so tsv glues them and converges on the
same input as the compact authoring. Prettier instead expands the spaced if onto its own lines,
landing on `variant_expanded.svelte` (block-style span, if kept multiline), a form both formatters
keep stable.

See [conformance_prettier_svelte.md §Svelte: Inline content block-style](../../../../../docs/conformance_prettier_svelte.md#svelte-inline-content-block-style).
