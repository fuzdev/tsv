# object_after_comma_block_blank_prettier_divergence

A block comment on the comma's line, with a blank line below it (`a, /* c */⏎⏎b`), in an object
pattern. Two rules meet:

- The comment stays behind the comma, leading the next property — the
  [end_of_line_block_comment](../end_of_line_block_comment_prettier_divergence/) rule. Prettier
  moves it across the comma to trail the previous property (`a /* c */,⏎⏎b`).
- The blank line keeps the pattern open, in both formatters.

tsv prints the comment on a line of its own with the blank below it, the form the object literal
takes:

```ts
const {
	a,
	/* c */

	b
} = o;
```

Both forms are stable in both formatters, so the divergence is in normalization:
`unformatted_ours_after_comma` writes each comment on the comma's line, and
`variant_before_comma` is what prettier makes of that. With no blank line the pattern stays on
one line, and an array pattern doesn't open on a blank line.

The comment written before the comma is a plain match —
[object_block_comment_blank_line](../object_block_comment_blank_line/).

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
