# no_value_trailing_own_line_comment_prettier_divergence

A comment on its own line after a mapped member **without a value type**
(`{ [K in T];⏎// c⏎}`).

- **tsv**: keeps the comment on its line after the member's `;`, and the author's blank line above
  it, as after a member with a value type. A comment on the member's line trails the member, and one
  ahead of the optional modifier stays ahead of it.
- **prettier**: moves each comment inside the brackets, behind the key's constraint.

## Reason

The rule of [no_value_comment](../no_value_comment_prettier_divergence/): a comment written after
the whole member refers to the member, so it does not cross the `]`.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
