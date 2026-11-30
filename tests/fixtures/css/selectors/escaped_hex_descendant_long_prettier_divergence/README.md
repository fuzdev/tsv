# Hex escape terminator before a descendant combinator, at the print width

The width twin of
[escaped_hex_descendant](../escaped_hex_descendant_prettier_divergence/): both spaces count
toward the line, and a selector that breaks at the combinator prints neither. The newline is
the escape's terminator (CSS Syntax 3 §4.3.7) and the continuation's indent is the combinator,
so the broken form is the same selector and formats to itself.

- **tsv**: 100 columns with both spaces stays on one line; 101 breaks.
- **prettier**: collapses the two spaces (and a break) to one, so its line is a column shorter
  and the two compounds merge into one.

See [conformance_prettier_css.md §CSS: Selectors](../../../../../docs/conformance_prettier_css.md#css-selectors).
