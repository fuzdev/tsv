# empty_catch_prettier_divergence

An `{#await}` with an **empty-body `:catch`** — `{#await promise catch error}{/await}`,
`{#await promise}x{:catch error}{/await}`. Both formatters **keep** the empty catch section, as
written, when it is authored glued: an empty `{:catch}` still *handles* a rejected promise (renders
nothing), and deleting it would let the rejection **propagate** — a behavior change, not a
formatting one. (An empty `:then` carries no such meaning — its `value` binding is unused when
nothing renders — so it is dropped by both.)

- **catch-shorthand** — `{#await promise catch error}{/await}`
- **empty `:catch` after content** — `{#await promise}x{:catch error}{/await}`
- **inline sibling** — an `<a>` directly before an empty-catch await keeps its closing `>`
  hugged (`</a>{#await …}`); the `>` is placed, never dropped (a dropped `>` is unreparseable)

The divergence is the **space-only** authoring. `unformatted_ours_spaces.svelte` authors the
sections with spaces (`{#await promise} {:catch error} {/await}`); tsv trims the render-free
spaces and folds it to the `input.svelte` shorthand. Prettier folds the section into the shorthand
too but keeps a space-only body, doubled (`{#await promise catch error}  {/await}`) —
`prettier_variant_spaces.svelte`, its stable form, which tsv likewise normalizes to `input.svelte`.

## Reason

◆stable_quirk — tsv converges the glued and space-only authorings on one form; prettier keeps a
form per authoring. See
[conformance_prettier_svelte.md §Svelte: Blocks](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks).

## Related

- [await/empty_sibling_gt](../empty_sibling_gt/) — a bare empty `{#await promise}{/await}` after a sibling (`>` hugged, in parity with prettier — not a divergence)
- [await/boundary_space_trim](../boundary_space_trim_prettier_divergence/) — space-only section boundaries glue inline (the surrounding-whitespace divergence)
