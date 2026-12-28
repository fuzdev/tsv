# before_operator_line_comment_line_separator_prettier_divergence

A line comment between an assignment's target and its operator, ended by U+2028 LINE SEPARATOR
(`unformatted_ours_line_separator.svelte`) or U+2029 PARAGRAPH SEPARATOR
(`unformatted_ours_paragraph_separator.svelte`). Both are ECMAScript `LineTerminator`s, so each
ends the `//` as a newline does, and the operator behind it is code.

`input.svelte` holds the same program with `\n` line ends, over plain and compound operators, a
member target, a chain, a block comment on either side of the `//`, and a `for` head.

**tsv** prints the gap itself, so the output holds `\n` whichever character the author wrote, and
the comment stays ahead of the operator:

```
a // c2
	+= 1;
```

**Prettier** also reads all of them alike, and relocates the comment to the end of the statement
(`a += 1; // c2`).

## Reason

◆comment_preservation. The placement is the one
[before_operator_line_comment](../before_operator_line_comment_prettier_divergence/) covers.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation) ("Variable binding to `=` line comment", which holds the assignment expression's gap).
