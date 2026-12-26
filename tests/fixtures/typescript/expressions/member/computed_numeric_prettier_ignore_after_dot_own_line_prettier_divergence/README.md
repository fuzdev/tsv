# computed_numeric_prettier_ignore_after_dot_own_line_prettier_divergence

A block that spells a format-ignore directive behind the `?.` of a numeric lookup, where no `//` ended
the object's line.

tsv: a directive glued to the lookup on a line of its own leads it, as a plain block does
(`arr.b()⏎/* prettier-ignore */ ?.[0]`). Behind a comment on a line of its own it stays behind the
`?.` where the author put it (`/* c */⏎?./* prettier-ignore */ [0]`). It shares its line with the
lookup in both places, so it freezes nothing.
Prettier: moves the glued one inside the brackets (`?.[/* prettier-ignore */ 0]`). Behind a comment on
a line of its own it moves both onto the object's line, the directive first.

## Reason

◆comment_preservation. The numeric form of
[computed_prettier_ignore_after_dot](../computed_prettier_ignore_after_dot_prettier_divergence/), whose
identifier key prettier leads with the same glued block where a call follows. Behind a `//` prettier
has no settled form:
[computed_numeric_prettier_ignore_after_dot](../computed_numeric_prettier_ignore_after_dot_prettier_divergence/).

See [conformance_prettier_ignore.md §On member lookups](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
