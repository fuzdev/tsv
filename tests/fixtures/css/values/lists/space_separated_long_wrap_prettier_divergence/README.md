# space_separated_long_wrap_prettier_divergence

When a CSS space-separated value's content fills exactly to printWidth and the declaration's
trailing `;` becomes the 101st char, Prettier keeps the line at 101; tsv wraps to stay ≤100.

tsv: wraps to respect printWidth (every line ≤100)
Prettier: tolerates the overage — the value content stays ≤100 and what follows it runs past:
one char for a bare `;` (a value content of 101 wraps for both), the whole ` !important;` behind an
important value, since Prettier's `fill()` doesn't count what its parent prints after it

## Reason

Print width. tsv treats printWidth as a hard limit, so it breaks one item early rather than let the
trailing terminator push the line to 101; Prettier leaves it on one line. Same precise 1-char
trailing-punctuation overage documented at [comma_separated_greedy_fill](../comma_separated_greedy_fill_prettier_divergence/).
See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values) ("Space-separated value wrap").

## Related

- [important_long](../important_long_prettier_divergence/) — the same boundary behind an ` !important`
- [function_item_alone_long](../function_item_alone_long_prettier_divergence/) — the last item is a
  function on a line of its own, which breaks inside its parens
- [transform_long](../../functions/transform_long_prettier_divergence/) — same pattern for function-heavy values
- [comma_space_separated_long](../comma_space_separated_long_prettier_divergence/) — comma + space variant
