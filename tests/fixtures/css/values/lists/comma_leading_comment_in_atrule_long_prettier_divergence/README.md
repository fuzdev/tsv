# comma_leading_comment_in_atrule_long_prettier_divergence

A comma list whose item opens with a comment, in a declaration inside an at-rule, where the rest of
the item doesn't fit beside the comment.

tsv: the item drops to a line of its own at the comment's level (`/* c */⏎word 2px,`)
Prettier: the item is indented one level under the comment (`/* c */⏎\tword 2px,`) — inside an
at-rule only; the same declaration in a top-level rule gets tsv's form

## Reason

One rule for one construct. Prettier aligns an item with its leading comment since the comment
annotates the item, and skips that under any at-rule ancestor (`!atRuleAncestorNode` in
`comma-separated-value-group.js`), so the layout of a declaration depends on whether its rule stands
inside a `@media`, `@supports` or `@layer`, and a `@font-face` descriptor's list, `src` above all,
always does. Nothing about the value changes there, so tsv lays it out
the same way everywhere. A function's arguments follow the same rule. Where the comment and the
item's first word fit on one line the two agree — the 100-column cell.
See [conformance_prettier_css.md §CSS: Values](../../../../../../docs/conformance_prettier_css.md#css-values)
("List item under its leading comment, inside an at-rule").

## Related

- [comma_leading_comment_long](../comma_leading_comment_long/) — the same list in a top-level rule,
  where the two agree
- [argument_leading_comment_long](../../functions/argument_leading_comment_long/) — the same rule for
  a function's arguments
