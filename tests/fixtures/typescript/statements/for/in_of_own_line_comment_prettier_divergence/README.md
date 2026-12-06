# in_of_own_line_comment_prettier_divergence

Line comments authored **inside** a broken `for-in`/`for-of` header — between the
binding and the `in`/`of` keyword, or between the keyword and the iterable
(`for (\n\tx // a\n\t\tin\n\t\tobj\n)`).

Prettier keeps each comment where the author placed it but not the header
layout: no break after `(`, the keyword and iterable joined
(`for (x // a⏎  in obj)`, `for (x in // a⏎obj)`), and `)` on the iterable's line;
tsv keeps the header fully broken with each comment between the operands. A **block**
comment authored inline in the same gaps (`for (x /* a */ in obj)`) stays inline
in both formatters — no divergence.

## Reason

The body drops to the next line in both. tsv treats the author's in-header comment placement as intentional,
consistent with its handling across if/else, try/catch, switch, for, while,
do-while.

See [conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md) §Comment relocation.
