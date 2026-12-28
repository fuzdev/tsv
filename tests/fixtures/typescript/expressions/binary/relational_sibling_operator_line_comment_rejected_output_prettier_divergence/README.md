# relational_sibling_operator_line_comment_rejected_output_prettier_divergence

A line comment between a `>` comparison's left operand and its operator, where an argument
ahead of the comparison opens on a `<` (`fn(a < b, c // c⏎> d)`).

**tsv** keeps the comment ahead of the operator, which keeps the `>` at the head of its line:

```
fn(
	a < b,
	c // c1
		> d
);
```

**Prettier** relocates the comment past the operator:

```
fn(
	a < b,
	c > // c1
		d
);
```

The variants end the `//` at U+2028 LINE SEPARATOR (`unformatted_ours_line_separator.svelte`) and
U+2029 PARAGRAPH SEPARATOR (`unformatted_ours_paragraph_separator.svelte`), which end a line
comment as a newline does.

## Reason

◆comment_preservation, and here the placement decides whether the output parses. `a < b, c >` is a
type-argument list when a line break follows the `>`, so tsc reads Prettier's line as `a<b, c>` and
rejects the `d` behind it. With the comment where the author wrote it, a token follows the `>` on
its own line and both comparisons stand.

Prettier throws on its own output, so its chain stops at `output_prettier.svelte`.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation) ("Binary operand to operator line comment").
