# Hex escape terminator before a prelude separator, at the print width

The width twin of
[media_escaped_hex_separator](../media_escaped_hex_separator_prettier_divergence/): both spaces
ahead of the `and` count toward the line, and stay when the query breaks behind it.

- **tsv**: 100 columns with both spaces stays on one line; 101 breaks.
- **prettier**: collapses the two spaces to one, fusing the media type with the `and`.

See [conformance_prettier_css.md §CSS: At-Rules](../../../../../docs/conformance_prettier_css.md#css-at-rules).
