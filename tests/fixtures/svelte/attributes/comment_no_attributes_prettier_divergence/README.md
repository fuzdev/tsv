# comment_no_attributes_prettier_divergence

A comment in the attribute-list region of a tag that carries **no attributes at all** keeps
the placement the author gave it. Prettier keeps the comment too, but re-lays it out in three
shapes.

A `//` on the tag-name line stays there under tsv (forcing the `>` / `/>` to the next line);
prettier moves it to its own line:

```svelte
<!-- tsv -->
<div // c
></div>

<!-- prettier -->
<div
	// c
></div>
```

An own-line `/* */` keeps its own line under tsv; prettier pulls it inline (`<div /* c */></div>`).
A mixed `/* c1 */ // c2` run keeps the block inline before the `//` under tsv; prettier puts each
comment on its own line.

Every other shape matches: an inline `/* */` stays inline, an own-line `//` keeps its own line,
and consecutive block comments keep their order. Every tag kind behaves the same way: HTML
elements (with or without content), components, void elements, `<slot>`, the special elements
that take no `this` binding (`<svelte:head>`, `<svelte:window>`), and the whitespace-sensitive
elements (`<pre>`, `<textarea>`), whose head is printed by a builder of its own.

## Reason

◆comment_preservation — the author's line choice is the signal; the `//` on the tag-name line
and the own-line block comment both carry it. See
[conformance_prettier.md §Comment Position Philosophy](../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and the catalog entry in
[§Svelte: Attributes](../../../../../docs/conformance_prettier_svelte.md#svelte-attributes).

## Related

- [comment_with_attribute](../comment_with_attribute/) — one real attribute present (not a divergence)
- [comment_same_line](../comment_same_line_prettier_divergence/) — the same-line `//` with attributes present, which prettier also moves to its own line
- [comment](../comment/) — own-line attribute-list comments with attributes present (matches prettier)
- [special_this_comment](../../special_elements/special_this_comment_prettier_divergence/) — the same region around a synthesized `this` binding
- [ws_sensitive_attr_comment_line](../../elements/ws_sensitive_attr_comment_line_prettier_divergence/) — the `//` forms in a whitespace-sensitive head, where the `>` hug is at stake
