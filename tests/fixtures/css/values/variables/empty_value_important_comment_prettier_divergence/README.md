# empty_value_important_comment_prettier_divergence

An empty custom-property value carrying `!important` and a trailing comment
(`--a: !important /* c */;`). The comment is part of the declaration and tsv keeps it,
normalizing the empty value to a single space like
[empty_value_important](../empty_value_important_prettier_divergence/).

Prettier keeps whatever spacing the source has before `!important`, as on the comment-free
form, so `prettier_variant_compact.svelte` (`--a:!important /* c */;`) and
`prettier_variant_spaces.svelte` (`--a:   !important /* c */;`) are stable under prettier,
and tsv normalizes both to input. The non-custom spelling, where prettier glues `:!important`
and tsv keeps one space, is
[css/tokens/important_empty_value](../../../tokens/important_empty_value_prettier_divergence/).

## Reason

◆stable_quirk. See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values) ("Empty custom-property value").
