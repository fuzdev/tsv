# empty_value_important_prettier_divergence

An empty custom-property value carrying `!important` (`--a: !important;`)
normalizes to a single space, like other empty custom-property values
(see [empty_value](../empty_value_prettier_divergence/)).

tsv: `--a: !important;` (one canonical form)
Prettier: `--a:!important;`, `--a: !important;`, `--a:   !important;` all kept as written

Prettier keeps whatever spacing the source has before `!important`, as it does on the bare
empty value; tsv prints one space. Every spelling parses to the same empty value — CSS
Syntax 3 §"Consume a declaration" trims the value's leading whitespace — so the spacing
prettier keeps carries nothing.

This is a `.css` fixture because the construct is pure CSS; the embedded path is
[empty_value_important_comment](../empty_value_important_comment_prettier_divergence/).

## Fixture Structure

- `input.css` — tsv canonical form (`--a: !important;`), which prettier also keeps
- `prettier_variant_compact.css` — prettier keeps `--a:!important;`; tsv normalizes to input
- `prettier_variant_spaces.css` — prettier keeps `--a:   !important;`; tsv normalizes to input

## Reason

◆stable_quirk. See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values) ("Empty custom-property value").
