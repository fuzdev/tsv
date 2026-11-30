# svelte_element_this_entity_quote_prettier_divergence

A quote written as a character reference in a `<svelte:element>` plain-string `this=` value.

- **tsv**: prints the source text, which holds at most one literal quote kind, so a delimiter
  always fits around it.
- **prettier**: prints the decoded text between double quotes, `this="a"b"`; the interior `"`
  ends the value early, and the output does not re-parse.

The other cases are
[svelte_element_this_entity](../svelte_element_this_entity_prettier_divergence/) (a reference
to anything but a quote) and
[svelte_element_this_double_quote](../svelte_element_this_double_quote_prettier_divergence/)
(a literal `"`).

See [conformance_prettier_svelte.md §Svelte: Attributes](../../../../../docs/conformance_prettier_svelte.md#svelte-attributes).
