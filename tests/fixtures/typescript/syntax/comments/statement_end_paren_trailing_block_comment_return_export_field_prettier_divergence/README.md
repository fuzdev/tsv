# statement_end_paren_trailing_block_comment_return_export_field_prettier_divergence

A block comment written last inside a grouping pair whose `)` ends a `return` / `throw`
argument, an `export default` value, or a class field's value: `return (a && b /* c */);`,
`return a && (b || c /* d */);`, `throw a + (b /* c */);`, `export default a + (b /* c */);`,
`p = a + (b /* c */);` — the stripped shell of a binary chain's last operand, the pair an
operator requires around it, and the argument's own shell.

**tsv**: the terminator gap of each of these statements opens where the value's printed content
ends, as an expression statement's and a declaration's do
([statement_end_paren_trailing_block_comment](../statement_end_paren_trailing_block_comment_prettier_divergence/)),
so the trailing run is the terminator's to emit and a same-line block trails the statement past
its `;` in **one** pass, from every authoring:

```ts
return a && (b || c); /* d */
export default a + b; /* c */
p = a + b; /* c */
```

The authorings are the shells (`unformatted_ours_parens`) and their ASI spellings with no `;`
(`unformatted_ours_parens_asi`), which format as their `;` twins — a class field's included. A
multi-line block trails a class field the same way, the value laid out as its comment-free twin. A
comment written after the shell keeps its place behind the one inside it
(`return a + (b /* c */) /* d */;` → `return a + b; /* c */ /* d */`), a pair the operator requires
stays (`return a + (b as T); /* c */`), and a field's comment past the `;` counts toward the line
at the width as a `return`'s does (`v` fits at exactly 100 columns, `w` would end at 101 and hangs
its value).

A `return` / `throw` argument that breaks prints the pair the statement hangs it in, and the
comment stays inside that pair, ahead of its `)` — where the argument fits there is no pair, and
the comment trails the `;`. Both forms sit at the width boundary here: the argument that fits
ends its line at exactly 100 columns, the one that breaks would end it at 101. A multi-line block
cannot print on the flat path, so it holds the pair open, and the chain inside lays out flat.

**Prettier**: reaches the same fixed point, but moves the comment out one pair per pass — its
first pass leaves the block before the `;` of a flat argument (`return a && b /* c */;`), and its
second moves it past; a nested shell takes a third pass (`audit_signature_parens.txt`,
`audit_signature_parens_asi.txt`). The divergence is the pass count, not the destination.

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Comment Position Philosophy and
[conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md) §Comment relocation.
