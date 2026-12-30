# own_line_block_comment_broken_list_prettier_divergence

A single-line block comment between a spread's `...` and its argument, in a list that breaks: a plain
block or a bundler annotation.

tsv: the comment shares the argument's line, whether the author wrote it glued to the dots or on a line
of its own:

```js
fn(
	.../* c */ a,
	bbb,
	ccc
);
```

Prettier: keeps the author's break after the comment while the list is broken, and an author blank
below it breaks the list by itself (`prettier_variant_glued`).

A JSDoc cast's comment is printed with the cast's own parentheses, and keeps the author's break ahead of
them in both formatters.

An argument that breaks whatever the width (`foo({⏎a: 1⏎})`) keeps the author's break in both formatters
([leading_comment_breaking_argument](../leading_comment_breaking_argument/)).

## Reason

◆design_choice. A single-line block forces no break, so the one after it is layout, and layout reads the
same whichever line the comment was written on. The blank yields with the break.

See [conformance_prettier.md §Authored breaks in value position](../../../../../../docs/conformance_prettier.md#authored-breaks-in-value-position)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
