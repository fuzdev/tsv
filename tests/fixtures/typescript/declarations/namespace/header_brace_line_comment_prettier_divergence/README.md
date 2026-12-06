# header_brace_line_comment_prettier_divergence

A line comment between a `namespace`/`module`/`declare global` header and its
body `{` keeps its own line, and the `{` drops below it. Prettier relocates the
comment past the `{` into the body, on its own line, expanding an empty body to hold it. The header's
name shape doesn't change the gap: a bare identifier, a dotted one, the `global`
keyword and a string-literal external-module name all take the same rule.

tsv: `namespace N1 // c1\n{` — the comment stays in the gap the author wrote it in
Prettier: `namespace N1 {\n\t// c1`

```
// tsv                          // prettier
namespace N1 // c1              namespace N1 {
{                                      // c1
	const a = 1;                       const a = 1;
}                                }
```

## Reason

Emitting this gap inline and then appending a bare `" {"` let the comment
**swallow the opening brace** (`namespace N1 // c1 {`), output that does not
reparse — content corruption, not a position change. So the gap must break after
a `//` either way; the only question left is where the comment goes, and tsv
keeps it where the author wrote it (see Comment Position Philosophy).

Prettier keeps a run in order, each comment on its own line inside the body
(`namespace N3 {⏎\t// c3⏎\t// c4`), so the divergence is position alone.

A single-line **block** comment in the gap carries no such hazard, so it
collapses onto the header line with `{` hugging it, matching prettier when
it is written there (`namespace N5 /* c8 */ {`). Written on its own line, prettier
moves it into the body instead —
[enum_namespace](../../../syntax/comments/declaration_head_body_own_line_block_enum_namespace_prettier_divergence/).

The rule is the same for every spelling of this header: the `module` keyword,
`declare global` (where `global` is both keyword and name, so the gap follows
it), and a dotted name (where the gap follows the innermost segment, the one
that owns the body).

This is the `namespace`/`module` face of the declaration header→`{` gap, whose
model is the class/interface header
([heritage_last_item_line_comment](../../class/heritage/heritage_last_item_line_comment_prettier_divergence/));
all four share `Printer::build_header_pre_body_doc`. The comment on the *other*
side of the same brace is [open_brace_comment](../open_brace_comment_prettier_divergence/).

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
