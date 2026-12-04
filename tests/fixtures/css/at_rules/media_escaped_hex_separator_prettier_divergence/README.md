# Hex escape terminator before a prelude separator

A hex escape takes up to six hex digits and then, optionally, **one** whitespace character,
its terminator, which belongs to the escape (CSS Syntax 3 §4.3.7). The whitespace after that
separates tokens, so `@media a\31  and (b: c)` is the media type `a1`, `and` and a feature,
and `@media a\31 and (b: c)` is the one ident `a1and` and a block.

- **tsv**: keeps both spaces in a media query, an `@import` tail and a `selector()` argument.
- **prettier**: collapses the two to one space, fusing the tokens.

See [conformance_prettier_css.md §CSS: At-Rules](../../../../../docs/conformance_prettier_css.md#css-at-rules).
