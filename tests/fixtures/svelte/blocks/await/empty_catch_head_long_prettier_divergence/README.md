# empty_catch_head_long_prettier_divergence

An `{#await}` whose only section is an **empty `{:catch}`** — kept, since it handles a rejection
([empty_catch_no_binding](../empty_catch_no_binding_prettier_divergence/)), but printing no body.
The section's marker rides in the head as the `catch` shorthand, so what follows the head is only
`{/await}`, and the block lays out as the section-less `{#await expr}{/await}` does: `{/await}`
hugged to the head at the 100/101 boundary alike, the head's arguments wrapping once it passes
print width and the close staying on the `)` line — with or without a binding.

- `input.svelte` — tsv's form: the head at exactly 100 columns, then at 101, for `catch` and
  `catch error`; an identifier head at the same boundary, which has no arguments to wrap and so
  breaks before its `catch` clause; a newline-authored body, which keeps the block form; and a
  catch pattern a line comment forces open inside a `{#if}` and an inline `<span>`, whose forced
  break reaches both parents, which go multiline while the block itself keeps `{/await}` hugged.
- `unformatted_ours_glued.svelte` — every hugged block authored on one line, the forced-open
  pattern's block hugged into its parents; tsv wraps the 101-column heads. The newline-authored
  body is a single newline here and in the full `{:catch}` section, a space then a newline in
  the other variants.
- `unformatted_ours_space_body.svelte` — the catch shorthand with a space-only body
  (`{#await fn(…) catch} {/await}`), which renders nothing and trims away.
- `unformatted_ours_catch_section.svelte` — the section written in full with a space-only body
  (`{#await fn(…)}{:catch} {/await}`); tsv folds it into the head shorthand.
- `unformatted_ours_space_pending.svelte` — a space-only pending before the space-only catch
  (`{#await fn(…)} {:catch} {/await}`), which folds away too.
- `unformatted_ours_dropped_then.svelte` — a space-only `{:then}` before the space-only catch
  (`{#await fn(…) then value} {:catch} {/await}`), which renders nothing and drops, marker and
  binding, so the catch folds into the head.
- `variant_hugged_parents.svelte` — the same document with no `{:catch}` at all and the `{#if}`
  and `<span>` hugged as authored, a form both formatters hold (with no catch there is no forced
  break for tsv to propagate).
- `output_prettier.svelte` — prettier keeps the empty `{:catch}` as the head shorthand but never
  width-wraps a block head, so every 101-column head stays on one line; and it drops the line
  comment inside the forced-open pattern (`catch { a, b }`), so nothing breaks the parents open.
- `divergent_variant_glued.svelte` — prettier's form of the glued authoring: the same unwrapped
  heads and dropped comment, with the `{#if}` and `<span>` kept hugged. tsv wraps the heads.
- `divergent_variant_catch_section.svelte` — prettier's form of every space-only authoring
  (`space_body`, `catch_section`, `space_pending`, `dropped_then`): it folds the section into the
  head shorthand as tsv does, but keeps the render-free space as a body — a blank line between
  `catch}` and `{/await}` at the top level, two spaces before `{/await}` inside the hugged
  parents. tsv trims the in-line spaces and keeps the blank-line block form as it keeps any
  newline-authored body.

A render-free body decides nothing about the layout under tsv: a space-only catch body prints the
same empty section as a glued one, so both settle on the hugged form. A newline-authored body keeps
the block form, the empty body's blank line between `catch}` and `{/await}`, as for any empty kept
section ([empty_catch_multiline](../empty_catch_multiline_prettier_divergence/)).

## Reason

◆print_width ◆content_preservation ◆stable_quirk — print width (tsv wraps a block head past 100
columns where prettier never does — see
[conformance_prettier.md §Print Width Philosophy](../../../../../../docs/conformance_prettier.md#print-width-philosophy)),
content preservation (prettier drops a line comment inside a `catch` pattern), and authoring
convergence (tsv trims the render-free space prettier keeps as a body). The entry is
[conformance_prettier_svelte.md §Svelte: Blocks](../../../../../../docs/conformance_prettier_svelte.md#svelte-blocks).
