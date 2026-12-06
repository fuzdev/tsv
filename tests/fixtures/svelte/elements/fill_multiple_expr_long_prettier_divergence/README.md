# fill_multiple_expr_long_prettier_divergence

Fill content with multiple expression tags that exceeds printWidth at a deep indent: tsv
lays the content out block-style and breaks the run at the whitespace boundary in front of
the first welded unit that no longer fits — `text2{…}` travels whole to the next line and
every expression stays intact. Prettier puts the content on its own line too, but keeps the
whole run on that line, ending it at exactly 100 by tearing the last ternary open across
four lines (`!==⏎1⏎? 's'⏎: ''` — `prettier_variant_compact.svelte`, its stable form).

Prettier also keeps the traveled form, so `input.svelte` is a fixed point of **both**
formatters and the divergence is one of normalization: `unformatted_ours_compact.svelte`
(the one-line authoring) converges to `input.svelte` under tsv and to the torn-ternary form
under prettier. `unformatted_ours_dangle.svelte` is the same torn run with the `<small>`
delimiters dangled (`<small⏎\t>{…`, overshooting at 101); tsv normalizes it to `input.svelte`
and prettier to `prettier_variant_compact.svelte`.

## Reason

Design choice. Both layouts fit within printWidth here; the whitespace boundaries in the run
are render-free, so tsv spends one and keeps every expression whole, where prettier keeps the
run packed and breaks inside an expression instead. The travel rule is
`fill_multi_expr_travel_long_prettier_divergence`'s (where prettier's packed run overshoots
printWidth); this fixture pins it at a deep indent, where prettier's tear lands at exactly 100.

See [conformance_prettier.md §Print Width Philosophy](../../../../../docs/conformance_prettier.md#print-width-philosophy);
cataloged in [conformance_prettier_svelte.md §Svelte: Elements](../../../../../docs/conformance_prettier_svelte.md#svelte-elements).
