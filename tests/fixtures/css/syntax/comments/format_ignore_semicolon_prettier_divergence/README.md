# format_ignore_semicolon_prettier_divergence

`/* format-ignore */` freezes a declaration with its `;`: the gap ahead of the `;` stays as written,
and a last declaration written without one gains none.

Prettier doesn't recognize `format-ignore`, so it formats those declarations (`b: c;`), all but the
gap behind `!important`, which it keeps with any directive or none
([important_trailing_whitespace](../../../declarations/important_trailing_whitespace_prettier_divergence/)).
The `prettier-ignore` controls are frozen by both, which `output_prettier.svelte` shows unchanged.

## Reason

`format-ignore` is a tsv-native directive, honored wherever `prettier-ignore` is.
See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive)
and [directives.md](../../../../../../docs/directives.md).

## Related

- [prettier_ignore_semicolon](../prettier_ignore_semicolon/) — every position, in the spelling both
  formatters honor
