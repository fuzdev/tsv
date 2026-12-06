# yield_open_paren_line_comment_prettier_divergence

A `//` line comment the author placed on the grouping `(` line of a `yield` / `yield*`
argument stays trailing the `(`; prettier moves it to its own line. The yield analog of the
return/throw
[keyword_open_paren_line_comment](../keyword_open_paren_line_comment_prettier_divergence/) —
the third restricted production.

tsv:

```ts
yield ( // c
	a = b
);
```

Prettier relocates `// c` onto its own line:

```ts
yield (
	// c
	a = b
);
```

`yield` is a restricted production — `yield [no LineTerminator here] AssignmentExpression`
(ECMA-262 §15.5) — so a comment that forces a break after the keyword is legal only inside
the grouping parens, and both formatters keep them. The only question is whether the comment
leads the argument line or trails the `(`: tsv preserves where the author wrote it, prettier
always leads.

## Reason

Comment placement is a deliberate authoring choice. See
[conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy),
cataloged in
[conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).

## Cases

The rule is independent of the argument kind — an assignment (`a = b`), a sequence (`a, b`),
a plain expression (`a`), and the delegating `yield*` all behave alike — and each appears in
both authorings.

- **`assign` / `seq` / `ident` / `delegate`** — the comment authored on the `(` line; these
  diverge.
- **`assignOwnLine` / `seqOwnLine` / `identOwnLine` / `delegateOwnLine`** — the comment
  authored on its own line below the `(`, which both formatters keep.

As in the return/throw sibling, tsv renders a sequence operand **bare** inside the hanging
parens (`( // c⏎a, b⏎)`) rather than double-wrapping it (`( // c⏎(a, b)⏎)`) — the hanging
parens are the grouping. A same-line **block** comment is not covered here.
