# optional_marker_line_comment_prettier_divergence

A line comment ahead of a mapped member's optional marker, with a block beside it
(`[K in keyof T] // c1⏎/* c2 */ ?: V`).

- **tsv**: the line comment trails the `]` and the marker drops to a continuation line with the value
  (uniform forced-continuation indent), the block ahead of it.
- **prettier**: moves the line comment into the brackets, trailing the constraint, and the block
  behind the `:` (`[⏎K in keyof T // c1⏎]?: /* c2 */ V`).

Two line comments, and a comment behind the marker, are
[optional_marker_multi_comment](../optional_marker_multi_comment_prettier_divergence/); the block
siblings are
[mapped_optional_marker_comment](../../mapped_optional_marker_comment_prettier_divergence/).

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
