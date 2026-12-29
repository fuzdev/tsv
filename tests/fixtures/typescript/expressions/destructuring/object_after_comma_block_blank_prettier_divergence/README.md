# object_after_comma_block_blank_prettier_divergence

A block comment on the comma's line, with a blank line below it (`a, /* c */⏎⏎b`), in an object
pattern. Two rules meet:

- The comment stays on the comma's line — the
  [element_after_comma_block_stranded](../element_after_comma_block_stranded_prettier_divergence/)
  rule. Prettier moves it across the comma to trail the previous property (`a /* c */,⏎⏎b`).
- The blank line keeps the pattern open, in both formatters.

The object literal takes the same form:

```ts
const {
	a, /* c */

	b
} = o;
```

`variant_before_comma` is prettier's form, and `variant_own_line` a comment the author gave a line
of its own; both are stable in both formatters. With no blank line the pattern stays on one line,
and an array pattern doesn't open on a blank line (`unformatted_ours_after_comma`).

The blank line written ahead of the comma instead (`a⏎⏎, /* c */⏎b`,
`unformatted_ours_blank_ahead_of_comma`) is kept too, below the comment.

The comment written before the comma is a plain match —
[object_block_comment_blank_line](../object_block_comment_blank_line/).

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
