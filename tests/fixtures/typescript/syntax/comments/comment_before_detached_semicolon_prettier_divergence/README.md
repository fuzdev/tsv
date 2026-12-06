# comment_before_detached_semicolon_prettier_divergence

An own-line comment in a statement's terminator gap, ahead of a `;` the author put on a line
of its own (`fn1()⏎// c⏎;`). The `;` prints back up on the statement's line and the comment
leads the next statement, keeping its own line — in both formatters, for every statement kind
here. The last two cases hold the same authoring at a member that is no statement: a
type-literal member, a control both formatters keep on its own line, and a class field,
where they part.

Prettier 3.10 ends a class property at its content, as it does a statement, so authored
with the field's `;` below the comment (`a = 1⏎/* c20 */;`,
`unformatted_ours_semi_after_comment`) it glues the block onto the next member's line. tsv
keeps the block on its own line above `b` (`input.svelte`'s form), departing from its own
statement rule above:

```ts
// tsv
a = 1;
/* c20 */
b = 2;

// prettier (variant_semi_after_comment)
a = 1;
/* c20 */ b = 2;
```

Both forms are fixed points in both formatters: prettier keeps `input.svelte` as written,
and tsv keeps prettier's form as written (`variant_semi_after_comment`), so the two part
only on this authoring, never on each other's output. Adopting prettier's placement would
re-seat the statement-gap seam on the class member walk, for an authoring real code does
not write.

## Reason

◆comment_preservation. The block was written on a line of its own; glued to `b` it becomes
that member's leading comment. See
[conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and
[conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
(Class field's own-line block ahead of a detached `;`).
