# prelude_semicolon_long_prettier_divergence

A single `and`-joined query in a prelude that ends in `;` instead of a block — `@custom-media`, whose
grammar has no block, and a blockless `@media` or `@supports` — at the 100/101 boundary.

tsv: counts the `;` and wraps after the last `and` that fits at 101 columns
Prettier: keeps a single media query inline at any width, and wraps `@supports` one column later (102)

## Reason

Print width. The `;` is on the prelude's line as the ` {` of a block is, so it is measured with it.
See [conformance_prettier_css.md §CSS: At-Rules](../../../../../docs/conformance_prettier_css.md#css-at-rules)
("@media line wrap", "@supports line wrap").

## Related

- [media_long](../media_long_prettier_divergence/) · [supports_long](../supports_long_prettier_divergence/) —
  the same preludes with a block
- [container_long](../container_long_prettier_divergence/) — `@container`, with a block and without
- [custom_media_comma_long](../custom_media_comma_long/) — a comma list, which both formatters break one
  query per line
