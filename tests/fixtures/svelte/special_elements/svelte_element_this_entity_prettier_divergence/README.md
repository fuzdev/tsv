# svelte_element_this_entity_prettier_divergence

A character reference in a `<svelte:element>` plain-string `this=` value
(`this="d&#105;v"`).

- **tsv**: prints the source text, as it prints every other attribute value.
- **prettier**: prints the decoded text, `this="div"`. Decoding changes the program where
  the decoded text reads as something else: `this="&amp;lt;"` (the name `&lt;`) becomes
  `this="&lt;"` and then `this="<"`, and `this="&#123;x}"` (the name `{x}`) becomes
  `this="{x}"` and then the expression `this={x}`.

A decoded quote breaks the markup outright: see
[svelte_element_this_entity_quote](../svelte_element_this_entity_quote_prettier_divergence/).

The parse decodes `value` and keeps the references in `raw`, as Svelte's does.

See [conformance_prettier_svelte.md §Svelte: Attributes](../../../../../docs/conformance_prettier_svelte.md#svelte-attributes).
