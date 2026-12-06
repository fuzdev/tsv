# empty_catch_no_binding_prettier_divergence

An `{#await}` with an **empty `{:catch}` that binds nothing** — the bare-section twin of
[await/empty_catch](../empty_catch_prettier_divergence/), whose sections all bind an `error`.
Both formatters keep the section; they differ on the empty branches around it and on a
space-only catch body.

The section carries no binding and no content, but its presence is behavior: without a catch
section Svelte's client runtime rethrows the rejection, while an empty one handles it and renders
nothing. The compiled component passes a catch callback in the first case and none in the second,
so the section must survive every pass.

- **catch-shorthand, empty body** — `{#await promise catch}{/await}`
- **after a pending body** — `{#await promise}text{:catch}{/await}`
- **after a then-shorthand body** — `{#await promise then value}{value}{:catch}{/await}`
- **block form** — the kept section keeps its own line, `{:catch}` and `{/await}` each on a line
  with the empty body's blank line between, exactly as for `{:catch error}`
  ([await/empty_catch_multiline](../empty_catch_multiline_prettier_divergence/))
- **after a newline-authored empty pending branch** — the block form, the pending branch and the
  catch each keeping an empty line
- **inside `<pre>`** — the same section in the whitespace-sensitive layout, and a space-only body,
  which there is rendered text and stays

`output_prettier.svelte` — prettier matches every case but two. It folds the newline-authored
empty pending branch into the head shorthand (`{#await promise catch}⏎⏎{/await}`), and it
**doubles** the space-only catch body inside `<pre>` (`{:catch} {/await}` → `{:catch}  {/await}`),
which changes the rendered text.

`unformatted_ours_space_body.svelte` gives every empty catch outside `<pre>` a space-only body,
which is render-free and trims away under tsv, so the section must survive as an empty one rather
than drop on the next pass. `divergent_variant_space_body.svelte` is prettier's stable form of it:
the space kept and doubled (`{:catch}  {/await}`), the newline-authored pending folded into
`{#await promise catch}  {/await}`, and the block-form close given a blank line as tsv gives it.

`unformatted_ours_glued.svelte` glues both block-form catches to the close (`{:catch}{/await}`, the
authoring with no body node at all), the second behind a single-newline pending.
`divergent_variant_glued.svelte` is prettier's stable form of it: the block-form catch kept glued
to the close, and the single-newline pending folded into `{#await promise catch}{/await}`.

`unformatted_ours_catch_first.svelte` writes the then-shorthand case catch-first
(`{#await promise catch}{:then value}{value}{/await}`), which both formatters fold into the `then`
shorthand with the catch following the body; prettier reaches `output_prettier.svelte` from it.

tsv rewrites both divergent variants to a third stable form: `input.svelte`'s layout for every
case it can still see, with the folded pending kept as the hugged `{#await promise catch}{/await}`
(the empty pending branch is gone from the source) and the `<pre>` body's two spaces kept as
rendered text.

## Reason

◆prettier_bug ◆stable_quirk — prettier changes rendered `<pre>` text by doubling a space-only
body, and keeps a form per authoring (a glued close, a kept space, a folded empty pending branch)
where tsv converges them. See
[conformance_prettier_svelte.md §Svelte: Blocks](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks).
