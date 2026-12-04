# operand_nested_paren_own_line_comment_prettier_divergence

A comment that cannot print on the argument's flat line — a `//`, an own-line comment, or a block
with a `//` behind it — written last inside a grouping pair down a `return` / `throw` argument's
right edge, below the argument itself: `return a + (b // c⏎);`, `return a + (b⏎// c⏎);`,
`throw a && (b || (c // c1⏎// c2⏎));`, `return a + (b /* c */ // d⏎);`, in a statement list and
in a clause body.

**tsv**: the argument's trailing region opens where its printed content ends, through every
stripped shell down its right edge, so the run is read as if it were written inside the
argument's own shell — which holds the pair the statement hangs the argument in, the run printed
inside it where it was written
([operand_paren_binary_own_line_comment](../operand_paren_binary_own_line_comment/),
[operand_paren_trailing_line_comment](../operand_paren_trailing_line_comment_prettier_divergence/)),
in **one** pass, from every authoring:

```ts
return (
	a + b
	// c
);
```

The authorings are the shells (`unformatted_ours_parens`) and their ASI spellings with no `;`
(`unformatted_ours_parens_asi`), which format as their `;` twins. The chain inside the pair lays
out as its comment-free twin. A comment written after the `)` stays behind the pair, past the `;`
(`return a + (b // c1⏎) /* t */;` → `return (⏎\ta + b // c1⏎); /* t */`), so the authored order
holds — deferring the `//` past the `;` instead would print it behind that block, and one more
`//` there would weld onto it.

**Prettier**: reaches the same fixed point, but its first pass breaks the chain inside the pair
too (`return (⏎\ta +⏎\tb⏎\t// c⏎);`, the `prettier_intermediate_parens` file), and its second
takes the break back. The divergence is the pass count, not the destination.

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Comment Position Philosophy and
[conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md) §Comment relocation.
