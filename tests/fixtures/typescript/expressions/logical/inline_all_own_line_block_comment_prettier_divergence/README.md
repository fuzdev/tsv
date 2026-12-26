# inline_all_own_line_block_comment_prettier_divergence

An own-line **block** comment between an operand and the operator after it, in a logical chain
whose every operator hugs a non-empty object or array:

```ts
x = b
	/* c */
	?? {
		k: 1
	};
```

**tsv** (`input.svelte`) keeps the comment ahead of the operator, where the author wrote it, and
joins it to the operand's line. In an operator gap no block comment forces a break, a multi-line
one included (that exception is the `=` and `:` gaps'), and here it trails the operand, so the
line it sat on was layout. The chain then breaks no line of its own, so it stays flat and
the hugged literal's body sits one level in, as with no comment at all:

```ts
x = b /* c */ ?? {
	k: 1
};
```

**Prettier** moves the comment past the operator and keeps its line there, which gives the
operand a line of its own and the continuation its indent. Both formatters keep that form
(`variant_relocated.svelte`), and both keep tsv's.

`unformatted_ours_own_line.svelte` is the own-line authoring. tsv reaches `input.svelte` from it
in one pass, at the first gap and at a later one, for a run and for a multi-line comment, and in
the positions whose chain takes a continuation indent. The indent answers for a line the output
breaks, never for one only the source has: indenting the body for the source's line break and
then joining the line leaves a body two levels in, which the next pass moves back.

The last script cells hold the other side: a comment on its own line **after** the operator does
break a line of the output, alone or below one ahead of the operator, so the body keeps the
indent ([inline_all_comment](../inline_all_comment/)).

## Reason

◆comment_preservation, sanctioned in
[conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
("Binary operand to operator own-line block comment"). The governing principle is
[conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
