# callee_line_comment_width_long_prettier_divergence

A `//` between a callee and its argument list, in a value whose line passes the print width with the
comment and not without it.

tsv measures the callee alone, so the value stays on the `=` line, and the `=` breaks only when the
callee itself is over width:

```ts
const v4 = x.a // ccc…
	(y);

const v6aaa… =
	x.a // c
		(y);
```

Prettier gives a trailing `//` no width either. It breaks a member callee off its head ahead of the
comment, and breaks after the `=` for a plain callee and for `new`, however short the line:

```ts
const v4 = x
	.a // ccc…
	(y);

const v10 =
	x // ccc…
	(y);
```

It moves the comment inside the parentheses of an `import()`.

## Reason

◆print_width. A line comment can't be broken, so its length is no reason to move the code ahead of it,
the rule both formatters follow behind any other member of a chain. Without the comment's width these
calls lay out as with a short comment:
[callee_line_comment_empty_args](../callee_line_comment_empty_args_prettier_divergence/) and
[callee_line_comment_args](../callee_line_comment_args_prettier_divergence/), which record the flat
member chain, the indented argument list and the `import()` gap.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation), [conformance_prettier.md §Uniform Forced-Continuation Indent](../../../../../../docs/conformance_prettier.md#uniform-forced-continuation-indent) and [§Print Width Philosophy](../../../../../../docs/conformance_prettier.md#print-width-philosophy).
