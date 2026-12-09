# `//` in a declaration block — Svelte Divergence

CSS has one comment syntax, `/* … */`; a `//` is two delim tokens. Svelte's
`parseCss` reads a declaration with a scan that takes everything up to the `:` as
the property, so `//x: y;` parses as a declaration whose property is `//x`. A
browser drops that declaration: `//x` is no property name.

**tsv** rejects at the `//` with `CSS has no '//' comments; use '/* ... */'`.
Read past, the comment's text would parse as the declaration `x: y` — an inert
line made live — and a formatter printing that tree would change what the
stylesheet does. prettier (postcss) reads `//x` as the property too and keeps the line as
written; on the trailing spelling (`color: red; // c: d;`) it throws `Unknown word`.

Because the canonical parser accepts the input, the rejection cannot be an
`input_invalid_*` fixture (which requires both parsers to reject). The
`tsv_rejects.txt` marker pins tsv's rejection while `expected_svelte.json`
records what Svelte keeps.

The message and its position at every site a `//` can stand — a rule start, a
selector, an at-rule block, a declaration block — are pinned by
`tests/css_line_comment_message.rs`.

See [conformance_svelte.md](../../../../../docs/conformance_svelte.md) §CSS
Parser Scope & Error Model ("Current behavior is hard-fail").
