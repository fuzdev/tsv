# Comment behind a hex escape in a raw prelude

A comment ends a hex escape, so a glued one (`\31/* c */a`) leaves the escape no terminator (CSS
Syntax 3 §4.3.7).

- **tsv**: puts one space on each side of a comment in `@custom-media`, at `@media`'s query level
  and in `@container`, between its name and its condition and in the condition's text. The one
  ahead is the escape's terminator, so a comment behind a terminated escape (`\31 /* c */`) gets no
  second.
- **prettier**: keeps these preludes as written, so it adds no space to the glued spelling.

Under `@supports` and `@import`, whose preludes both formatters space, the two agree
([escaped_hex_comment](../escaped_hex_comment/)).

See [conformance_prettier_css.md §CSS: At-Rules](../../../../../docs/conformance_prettier_css.md#css-at-rules)
("Comment behind a hex escape in a raw prelude").
