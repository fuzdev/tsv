# yield_operand_paren_line_comment_prettier_divergence

A `//` comment in the grouping `(`→operand gap of a plain `yield` whose operand is a decorated
class. The comment takes the hanging pair every restricted production takes
([yield_open_paren_line_comment](../../../syntax/comments/yield_open_paren_line_comment_prettier_divergence/)),
and that pair is also the one the class needs after `yield`
([yield_operand_paren](../yield_operand_paren_prettier_divergence/)), so tsv prints one pair, not
two (`yield ( // c⏎\t(⏎\t\t@dec…⏎\t)⏎)` would be a second fixed point one shell deeper):

```ts
yield ( // c
	@dec
	class {}
);
```

Prettier keeps the pair too, and relocates the comment to its own line inside it, as it does
for every restricted production:

```ts
yield (
	// c
	@dec
	class {}
);
```

## Reason

Comment placement is a deliberate authoring choice, and only the same-line authoring
diverges. See
[conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
(`yield`/`yield*` grouping `(`→argument line comment) and
[conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).

## Cases

- the comment authored on the `(` line, which diverges;
- the comment authored on its own line below the `(`, which both formatters keep.
