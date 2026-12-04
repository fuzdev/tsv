# Hex escape terminator before a value separator

A hex escape takes up to six hex digits and then, optionally, **one** whitespace character,
its terminator, which belongs to the escape (CSS Syntax 3 §4.3.7). The whitespace after that
is a separator, so `\31  2s` is the ident `1` and the dimension `2s`, and `\31 2s` is the one
ident `12s`. The same holds before a parenthesized block (`\31  (b)` is an ident and a block,
`\31 (b)` a function) and before a signed number or an operator (`\31  -1`, `\31  - 2px`).

- **tsv**: prints the terminator and the separator.
- **prettier**: collapses the two to one space, fusing the tokens.

Where nothing needs a space after the escape (`,`, `)`, `;`, `/`, `*`, `!important`) no second
space is printed, as in both formatters. One space alone is the terminator of a single
token, and an identity escape (`\,`) has none.

See [conformance_prettier_css.md §CSS: Values](../../../../../docs/conformance_prettier_css.md#css-values).
