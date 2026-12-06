# inline_element_wide_multiattr_long_prettier_divergence

The HTML-element counterpart of `inline_component_wide_multiattr_long`: a wide inline element with
several attributes (each of which *could* break onto its own line) is too wide to share a line with
the preceding text. tsv drops the whole element to its own line, where all its attributes still fit
on one line, keeps the preceding word (`and`) hugged, and lets the **space-authored** trailing text
(`tail1 tail2 tail3`) flow after the intact `</a>` — a short element (its content fits) packs like
any other fill word. Prettier instead hugs `and <a` onto the text line, breaks every attribute onto
its own line, puts the content block-style on its own line, and hugs the tail after `</a>` — see
`prettier_variant_compact.svelte` (prettier's stable form, which tsv normalizes back to
`input.svelte`).

tsv: word stays hugged, the whole element moves to its own line with attributes intact (each line
≤100), the space-authored tail flows after `</a>`
Prettier: keeps `and <a` on the text line and breaks the element internally (one attribute per line,
the content on its own line), hugging the tail onto `</a>`

This pins **element/component parity for the after-element fold**: unlike `inline_element_wide_long`
(whose single long attribute overflows even on its own line, so the drop falls out of the
content-overflow path), here the element's attributes *fit* on its own line, so it drops whole only
because the preceding text is too long — the same case the component fixture
`inline_component_wide_multiattr_long` covers. The trailing text **hugs the intact `</a>`** whatever
the authored boundary, exactly like the wide-content case (`inline_wide_content_trailing_long`): that
boundary is render-free, so a newline converges to the same form a space produces. The compact
authoring (`unformatted_ours_compact.svelte`) and the dangled authoring
(`unformatted_ours_attrs_hug.svelte`: one attribute per line, the content hugging both tags, the
closing `>` dangling before the tail) both normalize to this input. The drop does not isolate its
tail regardless of authoring.

## Reason

◆design_choice — moving the element versus opening it where it stands, plus the after-element fold.
Prettier's form fits (its widest line is 98), so this is not a print-width claim: both render the
same page, and tsv spends the collapsible space before the element to move it whole, attributes
intact, where prettier opens it at the end of the text line — the **sole divergence**. A *short*
dropped element then packs its trailing text like every other fill word (the tail flows after the
intact `</a>`), mirroring how `<el>x</el> tail` already stays inline; the move is the divergence,
not the tail placement. See
[conformance_prettier_svelte.md §Moving a run](../../../../../docs/conformance_prettier_svelte.md#moving-a-run-break-before-travel-and-welded-units)
and [§Svelte: Elements (Wide inline child own-line)](../../../../../docs/conformance_prettier_svelte.md#svelte-elements).
