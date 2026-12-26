# computed_prettier_ignore_after_dot_prettier_divergence

A format-ignore directive written behind a computed lookup's `?.`
(`arr // c⏎?.// prettier-ignore⏎[k]`): the `?.` before it on its line leaves the directive inert, so it
freezes nothing.

tsv: keeps it, and keeps it inert. It trails the object where the object's line is open
(`arr // prettier-ignore⏎?.[k]`); where a `//` or a comment printed on a line of its own ended that
line, it stays behind the `?.` where the author put it, with any comment written beside it. A block
directive glued ahead of the lookup shares the lookup's line, which leaves it inert too, so from a line
of its own it leads the link as a plain block does (`/* prettier-ignore */ ?.[k]`).
Prettier: moves a directive on the `?.` line onto a line of its own ahead of the lookup, where it reads
as honored, and moves other comments of the chain to the front of the declaration. Ahead of a literal
key it moves the directive inside the brackets, and without a call in the chain it prints the glued one
as written, source spacing included.

| Case                                       | tsv                                    | Prettier                                 |
| ------------------------------------------ | -------------------------------------- | ---------------------------------------- |
| `arr // c⏎?.// prettier-ignore⏎[k]`         | `?.// prettier-ignore⏎[k]` kept        | `// prettier-ignore⏎?.[k]`, own line     |
| `arr // c⏎?./* prettier-ignore */ [k]`      | `?./* prettier-ignore */ [k]` kept     | `/* prettier-ignore */⏎?.[k]`, own line  |
| `arr⏎/* c */⏎?.// prettier-ignore⏎[k]`      | `/* c */⏎?.// prettier-ignore⏎[k]`     | `/* c */⏎arr // prettier-ignore⏎?.[k]`   |
| `arr?.⏎/* prettier-ignore */ [  k  ]`       | `arr⏎/* prettier-ignore */ ?.[k]`      | kept as written, frozen                  |
| `arr?.⏎/* prettier-ignore */ [0]()`         | `arr⏎/* prettier-ignore */ ?.[0]()`    | `arr?.[/* prettier-ignore */ 0]()`       |

## Reason

◆comment_preservation. The computed form of
[prettier_ignore_after_dot](../prettier_ignore_after_dot_prettier_divergence/): printed alone on a line
of its own, the directive would be honored on the next pass and freeze the member the source left free.
A comment in this gap is printed once whatever its line, so a plain comment beside the directive is kept
with it.

Where a call follows an identifier key, both formatters lead with the glued block
([prettier_ignore_after_dot_own_line](../prettier_ignore_after_dot_own_line/)).

See [conformance_prettier_ignore.md §On member lookups](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive).
