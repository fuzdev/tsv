# callback_sole_param_open_brace_block_comment_long_prettier_divergence

A block comment kept on an expanded object type's `{` line is part of that line, so it counts toward
the print width there. The layout is the comment-free twin's while
the `{` line, comment included, fits; past it, the site breaks where it can.

- A callback's hugged sole parameter: at 100 the hug holds the `{` line; at 101 the arguments break
  out, where the comment-free twin still hugs.
- A type alias: at 100 the `{` line holds; at 101 the alias breaks after `=`, the object type on its
  own lines below it.

Widths are those of the `{` line holding the comment (`line_width`); each 101 cell is its 100 cell
with one more character in the name. Where a site has no break to take — a declaration's hugged
parameter, an annotation, a return type — the comment overflows the line instead, as a `//` there
does.

Prettier moves the comment into the body on its own line: it breaks the callback's arguments out at
both widths (the object type flat, the comment inline) and keeps both aliases on the `=` line.

- **tsv**: `fnN…N(lead, (a: { /* c1 */⏎\taaaa: A;⏎}) => {`
- **Prettier**: `fnN…N(⏎\tlead,⏎\t(a: { /* c1 */ aaaa: A }) => {`

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
and [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md)
§Hugged sole-parameter object type.
