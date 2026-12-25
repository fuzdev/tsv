# important_long_prettier_divergence

A value whose last item fits the line, but not with the declaration's ` !important;` behind it, at the
100/101 boundary.

tsv: counts ` !important`, a comment beside it and the `;` with the last item, which wraps at 101
columns (a grid value drops beneath the colon)
Prettier: its `fill()` doesn't measure what the declaration prints after the value, so the line overruns
by up to the whole tail; a grid value on one source line never breaks between its members

## Reason

Print width. tsv treats printWidth as a hard limit, so the tail's columns belong to the line it ends.
A break never goes ahead of ` !important` itself: a value with no break point of its own overruns (the
lone word, and the last word already alone on its line), as it does behind a bare `;`.
See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("Space-separated value wrap", "Grid value wrap") and
[§CSS: Layout](../../../../../../docs/conformance_prettier_css.md#css-layout) ("Greedy fill overflow").

## Related

- [comma_important_long](../comma_important_long/) — where Prettier counts the tail too: the break after
  the colon, and a function item of a one-per-line list
- [function_item_alone_long](../function_item_alone_long_prettier_divergence/) — the last item is a
  function on a line of its own
- [space_separated_long_wrap](../space_separated_long_wrap_prettier_divergence/) — the bare `;`
