# inline_component_else_body_long_prettier_divergence

A `{#if}` with a long text consequent and an inline-component (`<Comp>`) or HTML
inline (`<strong>`) **`{:else}` body**. When the construct exceeds printWidth, tsv
**drops the whole block** — consequent and `{:else}` body each onto their own line —
while prettier keeps the block inline and breaks the element instead, opening its
content onto its own lines with `</Comp>{/if}` hugged
(`{:else}<Comp>⏎\t\t\t{text}⏎\t\t</Comp>{/if}` — `divergent_variant_compact.svelte`, its
form from the compact authoring `unformatted_ours_compact.svelte` and from the dangled
authoring `unformatted_ours_hug.svelte`, `{text}</Comp⏎\t\t>{/if}`). tsv normalizes both
authorings to `input.svelte`; prettier's form it lays out with the block dropped but the
element's authored own-line content kept, a third stable form.

This is the non-first-section breakable case: the breakable element sits in `{:else}`,
behind an atomic consequent. tsv's uniform body-expand drops it cleanly in one pass
(the earlier breakable-hug path over-wrapped the head here — a 2-pass
non-idempotency now removed). At ≤100 chars the construct fits and stays inline in
both formatters.

## Reason

tsv expands a wrapped/overflowing block's body uniformly across all heads, sections,
and body shapes (one-pass `conditional_group`, no breakable special-case). See
[conformance_prettier_svelte.md §Svelte: Blocks](../../../../../docs/conformance_prettier_svelte.md#svelte-blocks).

## Related

- [if/element_body_long](../../blocks/if/element_body_long_prettier_divergence/) — the same drop with the breakable body in the consequent
- [if/long](../../blocks/if/long_prettier_divergence/) — head-wrap + dangle + body-expand for `{#if}`
