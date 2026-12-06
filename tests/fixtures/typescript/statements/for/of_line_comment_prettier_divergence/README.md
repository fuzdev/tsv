# of_line_comment_prettier_divergence

Prettier keeps `// before const` trailing the `(` (`for (// before const`),
`// after left` after the binding and `// after of` after the keyword, but does
not break after `(` or before `)`. It moves `// trailing` past the `{`
(`items) { // trailing`), and its second pass moves it into the body
(`audit_signature.txt`).

tsv: preserves each comment where the user placed it (inside the header)
Prettier: relocates the iterable→`)` comment and does not break after `(` or before `)`

## Reason

tsv treats user comment placement as intentional. Consistent with tsv's handling across if/else, try/catch, switch, for, while, do-while, labeled statements, and call chains.

See [conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md) §Comment relocation.
