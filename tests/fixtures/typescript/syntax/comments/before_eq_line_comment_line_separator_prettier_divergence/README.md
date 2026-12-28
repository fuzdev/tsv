# before_eq_line_comment_line_separator_prettier_divergence

A line comment ahead of an `=`, ended by U+2028 LINE SEPARATOR
(`unformatted_ours_line_separator.svelte`) or U+2029 PARAGRAPH SEPARATOR
(`unformatted_ours_paragraph_separator.svelte`). Both are ECMAScript `LineTerminator`s, so each
ends the `//` as a newline does, and the `=` behind it is code.

`input.svelte` holds the same program with `\n` line ends, at each construct with an `=` of its
own: declarators (a `for` head included), class fields, enum members, type aliases, and the
defaults of a parameter and of array and object patterns. The comment also sits early and late in
its gap, and beside a block comment.

**tsv** prints the gap itself, so the output holds `\n` whichever character the author wrote, and
the comment stays ahead of the `=`:

```
let a // comment1
	= 1;
```

**Prettier** also reads all of them alike, and relocates the comment, to the end of the line in
most of these constructs (`let a = 1; // comment1`). A type alias's comment crosses the `=`
instead, where prettier does not settle in one pass; `audit_signature.txt` pins its chain.

## Reason

◆comment_preservation. The placement is the one
[declarator_before_eq_line_comment](../../../declarations/variable/declarator_before_eq_line_comment_prettier_divergence/)
and its siblings at the other constructs cover.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation) ("Variable binding to `=` line comment").
