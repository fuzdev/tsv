# header_brace_line_comment_prettier_divergence

A line comment between an `enum` header and its body `{` keeps its own line, and
the `{` drops below it. Prettier relocates the comment past the `{` into the
body, on its own line, expanding an empty body to hold it.

tsv: `enum E // c1\n{` — the comment stays in the gap the author wrote it in
Prettier: `enum E {\n\t// c1`

```
// tsv                          // prettier
enum E // c1                    enum E {
{                                      // c1
	A                                  A
}                                }
```

## Reason

Emitting this gap inline and then appending a bare `" {"` let the comment
**swallow the opening brace** (`enum E // c1 {`), output that does not reparse —
content corruption, not a position change. So the gap must break after a `//`
either way; the only question left is where the comment goes, and tsv keeps it
where the author wrote it (see Comment Position Philosophy).

Prettier keeps a run in order, each comment on its own line inside the body
(`enum G {⏎\t// c3⏎\t// c4`, `enum H {⏎\t// c5⏎\t/* c6 */⏎}`), so the divergence is
position alone.

A single-line **block** comment in the gap carries no such hazard, so it
collapses onto the header line with `{` hugging it, matching prettier when
it is written there (`enum L /* c8 */ {`). Written on its own line, prettier
moves it into the body instead —
[enum_namespace](../../../syntax/comments/declaration_head_body_own_line_block_enum_namespace_prettier_divergence/).

This is the `enum` face of the declaration header→`{` gap, whose model is the
class/interface header ([heritage_last_item_line_comment](../../class/heritage/heritage_last_item_line_comment_prettier_divergence/));
all four share `Printer::build_header_pre_body_doc`. The comment on the *other*
side of the same brace is [open_brace_comment](../open_brace_comment_prettier_divergence/).

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
