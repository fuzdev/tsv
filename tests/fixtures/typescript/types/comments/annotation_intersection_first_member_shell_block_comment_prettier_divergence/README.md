# annotation_intersection_first_member_shell_block_comment_prettier_divergence

A block comment on its own line inside the redundant parens around the **first member** of
an intersection, in a type annotation (`p: (⏎/* c */⏎A) & B`). The parens strip, which
leaves the comment in the `:`→type gap, so that gap prints it: the parens do not print the
comment themselves. The same holds where the parens are further in, around the object type of
an indexed access.

Both formatters settle on `p: /* c */ A & B`. They differ in how many passes it takes:

- tsv prints it in one pass (`unformatted_ours_shell`).
- Prettier first keeps the author's break after the comment and splits the intersection
  (`prettier_intermediate_shell`), and its second pass joins the lines.

A comment written ahead of the parens is in the same gap, and prints before the one inside
them.

[annotation_leading_block](../annotation_leading_block_prettier_divergence/) covers the same
gap with no parens.

See [conformance_prettier_ts_comments.md §Comment normalization (stable quirks)](../../../../../../docs/conformance_prettier_ts_comments.md#comment-normalization-stable-quirks).
