# leading_column_prettier_divergence

A nested rule may begin with the column combinator (`||`), as with any leading
combinator (CSS Nesting's relative selectors): `a { || b {} }`, and the same inside
an at-rule's block. Svelte's `parseCss` reads it as the nested rule's leading
combinator; so does tsv.

tsv: `|| b` (spaces preserved, Svelte-compatible)
Prettier: `||b` (spaces removed; Svelte accepts this position either way)

## Reason

One spacing rule for the column combinator. Between two compounds Svelte's CSS parser
requires the spaces around `||` ([column](../column_prettier_divergence/)), so tsv prints
them; tsv keeps that one spelling for a leading `||` too rather than glue it only where
Svelte would still accept it.
See
[conformance_prettier_css.md §CSS: Selectors](../../../../../../docs/conformance_prettier_css.md#css-selectors).
