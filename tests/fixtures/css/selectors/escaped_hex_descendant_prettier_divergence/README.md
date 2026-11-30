# Hex escape terminator before a descendant combinator

A hex escape takes up to six hex digits and then, optionally, **one** whitespace character,
its terminator, which belongs to the escape (CSS Syntax 3 §4.3.7). The whitespace after that
is an ordinary whitespace token, so `.a\31  b` is the class `a1`, a descendant combinator and
the type `b`, and `.a\31 b` is the one class `a1b`.

- **tsv**: prints the terminator and the combinator, `.a\31  b`, whatever whitespace the
  author wrote for each.
- **prettier**: collapses the two to one space, `.a\31 b`, which merges the two compounds
  into one: a selector that matches different elements.

Where the next token is punctuation that ends the escape by itself (`>`, `,`, `{`, `)`),
no second space is printed, as in both formatters. One space alone is the terminator of a
single compound, and an identity escape (`\,`) has none.

See [conformance_prettier_css.md §CSS: Selectors](../../../../../docs/conformance_prettier_css.md#css-selectors).
