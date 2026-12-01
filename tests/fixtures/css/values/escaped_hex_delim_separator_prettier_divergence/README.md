# Hex escape terminator before a delimiter-led word

A hex escape takes one whitespace character as its terminator (CSS Syntax 3 §4.3.7), so
`b\31  =c` holds a separator behind it and is two words, and `b\31 =c` is one word. In a comma list
the two lay out differently: a list with an item of two words takes one item a line.

- **tsv**: prints the terminator and the separator in an item of a broken list, so it reads back as the two
  words it was laid out as. Elsewhere nothing turns on it and one space is printed
  (`b\31 =c`), as in prettier.
- **prettier**: collapses the two to one space, which it also reads as a separator, so it breaks
  the list for either spelling (`d, b\31 =c`).

A `/`, a `*` and a comment are members of their own whatever stands ahead of them, so they need no
second space ([escaped_hex_operator](../escaped_hex_operator/)).

See [conformance_prettier_css.md §CSS: Values](../../../../../docs/conformance_prettier_css.md#css-values)
("Hex escape terminator before a separator").
