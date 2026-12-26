# computed_numeric_prettier_ignore_after_dot_prettier_divergence

A format-ignore directive behind the `?.` of a numeric lookup, where a `//` ended the object's line
(`arr.b() // c⏎?.// prettier-ignore⏎[0]`).

tsv: keeps it behind the `?.`, where the author put it, with a plain comment written beside it. The
`?.` before it on its line leaves it inert, so it freezes nothing. This is the answer an identifier
key takes ([computed_prettier_ignore_after_dot](../computed_prettier_ignore_after_dot_prettier_divergence/));
prettier groups a numeric lookup with the call before it, so the two are laid out apart.
Prettier: never settles. It alternates between the directive on a line of its own ahead of the lookup
and the directive inside the brackets (`prettier_nonconvergent.txt`).

## Reason

◆comment_preservation. Printed alone on a line of its own, the directive would be honored on the next
pass and freeze the lookup the source left free.

See [conformance_prettier_ignore.md §On member lookups](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
