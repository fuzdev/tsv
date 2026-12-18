# Own-line comment between a rest parameter's decorator and its `...`

An own-line comment between an own-line decorator and a rest parameter's `...` keeps its
line, as the same comment does before a decorated identifier's binding
([parameter_decorator_comment](../parameter_decorator_comment/), `fn4`) — the decorators,
the comment run and the rest are one parameter group, broken by the line break after the
decorator.

## Why tsv Differs

prettier moves the comment past the `...` on its first pass (`output_prettier.svelte`:
`.../* c */⏎a`, `...// c⏎b`), then onto the decorator's line on its second
(`@dec /* c */⏎...a`), and joins the block-comment case onto one line on its third
(`audit_signature.txt` pins the chain). Its `typescript` parser gives a decorated
`RestElement` a range that opens at the first decorator, unlike every other decorated
parameter's, so the comment falls inside the rest and leads its argument. Three passes, three
positions, none the author's: tsv keeps the comment where it was written.

**Svelte's parser** rejects a decorated rest parameter outright (`expected_ours.json`;
`expected_svelte.json` the canonical parser's error) — the correction
[parameter_rest](../parameter_rest_svelte_divergence/) states.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation),
[conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections),
and the frame's comment-position rules in
[conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
