# boundary_control_space_prettier_divergence

A value whose string is glued to a U+000B (vertical tab) or a U+0085 (next line) at its start or
end. Neither is CSS whitespace (CSS Syntax 3 §4.2), so each is value text, as a non-ASCII space
is ([boundary_nonascii_space](../boundary_nonascii_space_prettier_divergence/)).

- **tsv**: keeps the glued run as it stands.
- **prettier**: splits the run into a word and a string and puts a space between them
  (`content: <VT>'b'` → `content: <VT> 'b'`).

The spellings both formatters keep are [control_not_separator](../control_not_separator/).

See [conformance_prettier_css.md §CSS: Values](../../../../../docs/conformance_prettier_css.md#css-values)
("Single value glued to a non-ASCII or control space").
