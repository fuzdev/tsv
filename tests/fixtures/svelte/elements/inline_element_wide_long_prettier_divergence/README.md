# inline_element_wide_long_prettier_divergence

Parity guard for the wide-inline-element case: a wide HTML inline element (`<a>`) at
the same boundary as `inline_component_wide_long`. tsv drops the whole element to its
own line and keeps the preceding word (`and`) hugged — **identical in shape** to the
component fixtures.

This fixture exists so that:

1. the wide-element behavior holds alongside the component case, and
2. element and component output stay byte-identical in shape (one shape, not two).

tsv: word stays hugged, the whole element moves to its own line (each line ≤100)
Prettier: keeps `and <a` on the text line and breaks the element internally (the
attribute wraps, the content goes block-style onto its own line) — see
`prettier_variant_compact.svelte` (prettier's stable form, which tsv normalizes back to
`input.svelte`). The dangled authoring (`unformatted_ours_attrs_hug.svelte`: content
hugging both tags, the closing `>` dangling before the tail) normalizes to `input.svelte`
too.

## Reason

◆design_choice — moving the element versus opening it where it stands. Prettier's form fits
(its widest line is 98), so this is not a print-width claim: both render the same page — the space
before the element collapses to one at compile and the content edges prettier breaks are trimmed —
and tsv spends that space to move the whole element to the next line intact rather than opening it
at the end of the text line. See
[conformance_prettier_svelte.md §Moving a run](../../../../../docs/conformance_prettier_svelte.md#moving-a-run-break-before-travel-and-welded-units)
and [§Svelte: Elements (Wide inline child own-line)](../../../../../docs/conformance_prettier_svelte.md#svelte-elements).
