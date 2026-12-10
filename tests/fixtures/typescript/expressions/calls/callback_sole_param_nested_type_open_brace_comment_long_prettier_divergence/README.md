# callback_sole_param_nested_type_open_brace_comment_long_prettier_divergence

A callback argument whose hugged sole parameter's object type holds a nested object type, is written
expanded, and carries a block comment on its `{` line. The hug must hold the line of the member
holding the nested type
([callback_generic_function_nested_type_long](../callback_generic_function_nested_type_long_prettier_divergence/),
[callback_sole_param_nested_type_long](../callback_sole_param_nested_type_long/)), and the comment
is not part of that line: it stays on the `{` line
([callback_sole_param_open_brace_block_comment](../callback_sole_param_open_brace_block_comment_prettier_divergence/)),
so the boundary is the comment-free signature's. At 100 the hug holds the member's line and tsv
keeps the hug; at 101 the hug would break the nested type, so the arguments break out. The cells: a
generic `function` and an arrow, each at 100 and 101 (the member's line in the hug).

Prettier keeps the generic `function`'s object type flat at 100, the comment inline, and breaks the
type parameter list instead (**Generic `function` callback hug**); in the other cells it moves the
comment into the body on its own line and breaks the arguments out.

- **tsv**: `fn(lead, function <T>(a: { /* c1 */⏎\tb: { c: C…; e: E };⏎\td: D;⏎}) {`
- **Prettier**: `fn(lead, function <⏎\tT⏎>(a: { /* c1 */ b: { c: C…; e: E }; d: D }) {`

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
and [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md)
§Hugged sole-parameter object type and §Generic `function` callback hug.
