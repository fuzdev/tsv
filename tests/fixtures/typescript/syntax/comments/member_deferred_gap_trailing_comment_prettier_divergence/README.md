# member_deferred_gap_trailing_comment_prettier_divergence

A member whose gap defers a run past its `;` (`a = 1 // c1⏎/* c2 */; // c3`): the member's
doc ends on a later line, so a comment trailing that `;` takes the line below, distinct and in
source order — in a class, an interface and a type-literal body alike.

Authored with the `;` on its own line (`unformatted_ours_semi_own_line`), tsv prints
`input.svelte`'s form. In a class body prettier reorders the run: the `//` that trailed the
`;` moves ahead of the block written before it, and the block glues onto the next member.

```ts
// tsv
a = 1; // c1
/* c2 */ // c3
b = 2;

// prettier (variant_semi_own_line)
a = 1; // c1
// c3
/* c2 */ b = 2;
```

Both formatters keep prettier's form as written (`variant_semi_own_line`). The interface and
type-literal bodies agree.

## Reason

◆comment_preservation. The two comments change order and the block changes owner. See
[conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and
[conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
(Class member's deferred run, reordered).
