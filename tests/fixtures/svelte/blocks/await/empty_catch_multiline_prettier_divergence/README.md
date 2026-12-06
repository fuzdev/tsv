# empty_catch_multiline_prettier_divergence

The **block (multiline)** counterpart to [await/empty_catch](../empty_catch_prettier_divergence/):
an `{#await}` with an **empty-body `:catch`** whose sibling sections render block-style. Both
formatters keep the empty catch — it still *handles* a rejected promise (renders nothing), so
deleting it would let the rejection **propagate**. (An empty `:then` carries no such meaning and is
dropped, matching prettier.) What diverges is how the kept section lays out.

In the block form tsv gives the kept section its own line like any other: `{:catch error}` and
`{/await}` each sit on their own line, with the empty body's blank line between them. (Inline, the
same section collapses and the markers glue — `{#await p}x{:catch e}{/await}` — see
[await/empty_catch](../empty_catch_prettier_divergence/); the separators are soft, so they vanish
when the construct fits and become newlines when it breaks.)

- **empty `:catch` after a multi-node pending body**
- **full form (pending + then bodies), empty `:catch`**

**One fixed point, however the block was authored.** Every authoring converges on `input.svelte`
under tsv — the block layout is reached either by authoring it across lines or by *breaking*, and
the empty catch lands the same way in both. Prettier keeps a form per authoring:

- `unformatted_newline.svelte` — the empty catch on its own line without the blank
  (`{:catch error}⏎{/await}`); both formatters normalize it to `input.svelte`.
- `prettier_variant_glued.svelte` — the empty catch glued to the close (`{:catch error}{/await}`)
  inside an otherwise block-form await. Prettier keeps it as written; tsv gives the close its own
  line.
- `unformatted_ours_space_only.svelte` — the same document authored **inline** (bodies glued, a
  space in the catch), which reaches the block layout by breaking.
  `prettier_variant_space_only.svelte` is prettier's stable form of it: the catch and its blank line
  as in `input.svelte`, but each body **hugged** to the tag before it
  (`{#await promise}<p>a</p>⏎\t<p>b</p>{:catch error}`), prettier's boundary-whitespace-driven
  block-body layout. tsv normalizes it to its uniform body-drop.

`divergent_variant_body_hug.svelte` is that hugged block-body layout with no catch at all
(`{#await promise}<p>a</p>⏎\t<p>b</p>{/await}`), which prettier holds stable. tsv rewrites it to its
uniform body-drop (a distinct third stable form) — see
[§Svelte: Blocks — uniform body drop](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks).

## Reason

◆stable_quirk — tsv converges the glued, own-line and inline authorings on one block layout
where prettier keeps the glued close and the hugged bodies as written. See
[conformance_prettier_svelte.md §Svelte: Blocks](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks).

## Related

- [await/empty_catch](../empty_catch_prettier_divergence/) — the inline-form empty catch
- [await/boundary_space_trim](../boundary_space_trim_prettier_divergence/) — space-only section
  boundaries glue inline (the boundary-whitespace divergence)
