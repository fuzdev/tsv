# Hex escape terminator before a value separator, at the print width

The width twin of [escaped_hex_separator](../escaped_hex_separator_prettier_divergence/): both
spaces count toward the line, and a value that breaks at the separator prints neither. The
newline is the escape's terminator (CSS Syntax 3 §4.3.7) and the continuation's indent is the
separator, so the broken form holds the same two tokens and formats to itself.

- **tsv**: 100 columns with both spaces stays on one line; 101 breaks.
- **prettier**: collapses the two spaces (and a break) to one, fusing the two tokens.

See [conformance_prettier_css.md §CSS: Values](../../../../../docs/conformance_prettier_css.md#css-values).
