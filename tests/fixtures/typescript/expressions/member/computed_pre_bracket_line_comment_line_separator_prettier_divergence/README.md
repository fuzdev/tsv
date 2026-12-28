# computed_pre_bracket_line_comment_line_separator_prettier_divergence

A line comment between a computed access's object and its `[`, ended by U+2028 LINE SEPARATOR
(`unformatted_ours_line_separator.svelte`) or U+2029 PARAGRAPH SEPARATOR
(`unformatted_ours_paragraph_separator.svelte`). Both are ECMAScript `LineTerminator`s, so each
ends the `//` as a newline does, and the bracket behind it is code.

`input.svelte` holds the same program with `\n` line ends, over an optional access, a literal key,
a later lookup, a lookup behind a call and behind a kept or a stripped pair, a block comment on
either side of the `//`, a `//` past the `?.`, an assignment target and an operand of `return`.

**tsv** prints the gap itself, so the output holds `\n` whichever character the author wrote, and
the comment stays outside the brackets:

```
const a = arr // c1
	[i];
```

**Prettier** also reads all of them alike, and hoists the comment out to lead the expression:

```
const a =
	arr // c1
	[i];
```

## Reason

◆comment_preservation. The placement is the one
[computed_pre_bracket_line_comment](../computed_pre_bracket_line_comment_prettier_divergence/)
covers.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation) ("Computed member-access object to `[` line comment").
