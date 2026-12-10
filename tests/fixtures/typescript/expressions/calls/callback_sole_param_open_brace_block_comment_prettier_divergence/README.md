# callback_sole_param_open_brace_block_comment_prettier_divergence

A block-bodied callback argument whose hugged sole parameter's object type is written expanded,
with a block comment on the object type's `{` line. tsv keeps the comment on the `{` line, the rule
for every object and type literal the author expanded
([type_literal_open_brace_comment](../../../types/type_literal_open_brace_comment_prettier_divergence/)),
and keeps the hug with the authored expansion, the layout of the comment-free signature
([callback_sole_param_block_body_hug](../callback_sole_param_block_body_hug_prettier_divergence/)).
Prettier collapses the object type into a flat hug, the comment inline.

- **tsv**: `fn(lead, (a: { /* c1 */⏎\tb: C;⏎\td: D;⏎}) => {`
- **Prettier**: `fn(lead, (a: { /* c1 */ b: C; d: D }) => {`

Moving the comment off the `{` line instead leaves it on a line of its own, where it forces the
object type's break and the hug's refusal on the next pass: one authoring, two layouts. Kept on the
`{` line, the comment is part of that line: the layout is the comment-free twin's
while the `{` line, comment included, fits the print width, and past it the arguments break out
([callback_sole_param_open_brace_block_comment_long](../callback_sole_param_open_brace_block_comment_long_prettier_divergence/)).

The cells: an arrow as the last argument, a `function`, `new`, a generic `function`, an optional
parameter, a destructured parameter's annotation (the kept break carries into the pattern beside
it, as it does without the comment), a return type, a redundant paren shell around the object type
(`unformatted_ours_paren_shell` writes it; tsv strips it to `input`), the first argument, a member call, a doc block, two blocks, and a template expression. Controls: the
comment-free twin, which takes the same layout; the object type written flat, which stays a flat
hug with the comment inline in both formatters; an own-line comment below the `{`-line block, and
an own-line block, each of which breaks the arguments out in both formatters; and a `format-ignore`
directive on the `{` line, which is inert there (a directive freezes what follows only when it is
alone on its line), so the member after it formats.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
and [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md)
§Hugged sole-parameter object type.
