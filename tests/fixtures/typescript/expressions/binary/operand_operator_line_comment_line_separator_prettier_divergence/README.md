# operand_operator_line_comment_line_separator_prettier_divergence

A line comment between a binary operand and its operator, ended by U+2028 LINE SEPARATOR
(`unformatted_ours_line_separator.svelte`) or U+2029 PARAGRAPH SEPARATOR
(`unformatted_ours_paragraph_separator.svelte`). Both are ECMAScript `LineTerminator`s, so each
ends the `//` as a newline does, and the operator behind it is code.

`input.svelte` holds the same program with `\n` line ends, over every binary and logical
operator, with a block comment on either side of the `//`, in the later gaps of a chain, and
inside and behind an operand's kept pair.

**tsv** prints the gap itself, so the output holds `\n` whichever character the author wrote:

```
x =
	a // c1
	+ b;
```

**Prettier** also reads all of them alike, and relocates the comment past the operator:

```
x =
	a + // c1
	b;
```

## Reason

◆comment_preservation. The placement is the one
[operand_operator_line_comment](../operand_operator_line_comment_prettier_divergence/) covers.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation) ("Binary operand to operator line comment").
