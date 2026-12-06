# statement_end_paren_own_line_comment_prettier_divergence

A comment on a line of its own, written last inside a grouping pair whose `)` ends a statement's
value — `q = x + (y⏎// c⏎);`, `x = y + (z * w⏎/* c1 */⏎);`, a `//` with an own-line `//` after
it (`x = y + (z * w // c1⏎// c2⏎);`), and a block with a `//` behind it
(`x = a + (b /* c */ // d⏎);`) — at an expression statement, a declaration, an arrow body, a
`yield`, a clause body, a class field and `export default`.

**tsv**: the statement's terminator gap takes over the value's trailing run whatever its
comments, so the run prints past the `;` in source order, each own-line comment on a line of its
own at the statement's indent, in **one** pass, from every authoring:

```ts
q = x + y;
// c

x = y + z * w; // c1
// c2

x = a + b; /* c */ // d
```

The authorings are the shells (`unformatted_ours_parens`) and their ASI spellings with no `;`
(`unformatted_ours_parens_asi`), which format as their `;` twins. An author blank above the
comment stays. A clause body's comment — an `if`'s, a loop's, one nested in a function body, one
ahead of an `else` — lands at the level of the construct that holds the clause, below the
statement, where the reparse reads it from the gap after the clause. A comment written past the
`;` follows the run on a line of its own, behind a clause and in a `switch` case alike. A class
field's comment stays in the class body.

**Prettier**: reaches the same fixed point, but its first pass breaks the value and leaves the
comment indented under it (`q =⏎\tx +⏎\ty;⏎\t// c`), and its second takes it back — the
divergence is the pass count, not the destination. The exception is a block written past the `;`
(`if (t) q = a + (b⏎// c⏎); /* e */`): prettier's fixed point moves it ahead of the run
(`q = a + b; /* e */⏎// c`), where tsv keeps source order. From the ASI spelling of the `yield` cell prettier's fixed point keeps the run inside a
pair around the argument (`yield (⏎a && (b || c)⏎// c⏎)`). Prettier's chain from the shells is
the `audit_signature_parens` file, and from their ASI spellings the
`audit_signature_parens_asi` file.

The run behind the shell's `)` keeps a line of its own too
([statement_end_paren_line_comment_run](../statement_end_paren_line_comment_run_prettier_divergence/));
the same-line block twin is
[statement_end_paren_trailing_block_comment](../statement_end_paren_trailing_block_comment_prettier_divergence/).

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Comment Position Philosophy and
[conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md) §Comment relocation.
