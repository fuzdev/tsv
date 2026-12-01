# optional_marker_multi_comment_prettier_divergence

Two line comments around a mapped member's optional marker (`[K in keyof T] // c1⏎// c2⏎?: V`),
or a line comment and a block behind the marker (`// c3⏎? /* c4 */ : V`).

- **tsv**: the first trails the `]`, the second keeps its own line, and the marker drops to a
  continuation line with the value; a comment behind the marker joins the run ahead of it.
- **prettier**: has no stable form for two line comments, or for the block authored behind the
  marker. It moves the second comment between the brackets and the value `:`
  (`prettier_nonconvergent.txt`).

The block authored ahead of the marker, which prettier settles, is
[optional_marker_line_comment](../optional_marker_line_comment_prettier_divergence/).

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
