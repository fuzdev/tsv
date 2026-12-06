# comment_before_detached_semicolon_prettier_divergence

An own-line comment in a statement's terminator gap, ahead of a `;` the author put on a line
of its own (`fn1()⏎// c⏎;`). The `;` prints back up on the statement's line and the comment
leads the next statement, keeping its own line — in both formatters, for every statement kind
here. The controls hold the same authoring at a member that is no statement: a type-literal
member and a class field, where the comment stays on its own line between the two members.

They part on one control. Authored with the class field's `;` below the comment
(`a = 1⏎/* c20 */;`, `unformatted_ours_semi_after_comment`), tsv prints `input.svelte`'s
form, the block on its own line above `b`; prettier glues the block onto the next member's
line:

```ts
// tsv
a = 1;
/* c20 */
b = 2;

// prettier (variant_semi_after_comment)
a = 1;
/* c20 */ b = 2;
```

Both formatters keep prettier's form as written (`variant_semi_after_comment`).

## Reason

◆comment_preservation. The block was written on a line of its own; glued to `b` it becomes
that member's leading comment. See
[conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and
[conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
(Class field's own-line block ahead of a detached `;`).
