# head_body_glued_block_operand_pair_prettier_divergence

A block comment glued ahead of a non-block body whose first operand takes a pair of its own: a
sequence, or an operand the printer parenthesizes. The author wrote the comment on its own line
below the header, with no pair around it (`unformatted_ours_own_line.svelte`):

```js
if (a)
	/* c */ b, d;
```

tsv (`input.svelte`) prints it inside the pair, against the operand it leads. Nothing then
leads the body, so the body follows the header:

```js
if (a) (/* c */ b, d);
```

Prettier attaches the comment to the whole body and prints it in front of the pair, below the
header (`variant_own_line.svelte`):

```js
if (a)
	/* c */ (b, d);
```

Both formatters keep that form as written, since there the author put the comment outside the
pair. From tsv's own form prettier moves the comment out and leaves it on the header's line
(`output_prettier.svelte`).

The placement is the required-pair rule's. The break follows it: a break kept above
`(/* c */ b, d)` would stand on nothing at the next pass, where the comment no longer leads the
body.

See
[conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
(The header→body gap for a non-block body).
