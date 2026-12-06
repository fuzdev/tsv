# chain_nested_shell_line_comment_prettier_divergence

A line comment trailing a **parenthesized assignment** that is a segment of an
assignment chain (`x = y = (a = c // c)`).

**tsv** keeps the comment inside the parens, trailing the operand, so the pair opens and
the chain breaks one segment per line around it. **Prettier** strips the parens and
floats the comment out past the `;` (`x = y = a = c; // c`).

## Reason

The chain's segment is the same value-position parenthesized assignment the 2-segment
and initializer spellings hold (`x = (a = c // c)`,
[init_assignment_paren_line_comment](../../../statements/variable/init_assignment_paren_line_comment_prettier_divergence/)),
and tsv answers it the same way: a `//` keeps the pair it was written in, rather than
crossing the `)` and the `;`. The block-comment twin matches prettier
([chain_nested_shell_trailing_comment](../chain_nested_shell_trailing_comment/)).

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
