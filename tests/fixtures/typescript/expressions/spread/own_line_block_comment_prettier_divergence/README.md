# own_line_block_comment_prettier_divergence

A single-line block comment on a line of its own between a spread's `...` and its argument collapses to
the inline form:

```js
fn(...
/* c */
a);
```

Both formatters settle on `fn(.../* c */ a)`; they differ in how many passes it takes.

- **tsv** collapses it in one pass, as it does the comment written glued to the dots: nothing can
  precede the comment on the `...` line, so its own line is gone in either authoring and the break after
  it is layout.
- **Prettier** glues the comment to the dots and keeps the break on its first pass
  (`fn(⏎.../* c */⏎a⏎)`, pinned by `prettier_intermediate_own_line.svelte`), and collapses that on its
  second.

That first form is the bug this fixture guards. A JSDoc cast and a bundler annotation take the same
answer, and so does a run whose last comment leads the argument (`/* c */⏎/* d */ a`). A second comment
on a line of its own (a JSDoc cast's among them), a multi-line block, and a line comment end their line, so the argument stays below
them in both formatters.

`await` and `new` give their operand's gap the same rule
([await_new_operand_own_line_block_comment](../../await_new_operand_own_line_block_comment_prettier_divergence/)).

## Reason

◆prettier_bug. See
[conformance_prettier.md §Authored breaks in value position](../../../../../../docs/conformance_prettier.md#authored-breaks-in-value-position)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
("Pass-count gaps").
