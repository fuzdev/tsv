# constraint_default_shell_own_line_block_comment_prettier_divergence

A single-line block comment on its own line inside redundant parens at the start of a type
parameter's `extends` constraint or `=` default. The parens strip, which leaves the comment
in the keyword→value gap, so it takes the form
[constraint_default_own_line_block_comment](../constraint_default_own_line_block_comment_prettier_divergence/)
gives it with no parens: inline after the keyword, with the `<…>` list collapsed.

- Where the parens are around the whole bound (`T extends (⏎/* c */⏎U /* d */)`), the
  comment at their end follows the bound.
- Where they are around its first part (an array's element, an indexed access's object, an
  intersection's first member), the keyword's gap prints the comment and the parens do not,
  so it prints once.
- A union breaks after the keyword with the comment on its own line above it. Prettier
  prints the same.

**Prettier** moves the comment ahead of the keyword (`T /* c */ extends U`), and takes two
passes to get there: its first keeps the comment after the keyword and breaks the line
behind it (`prettier_intermediate_to_variant_shell`), and its second moves the comment
(`variant_shell`, a stable form in both formatters). **tsv** keeps the comment after the
keyword, where the author wrote it.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
