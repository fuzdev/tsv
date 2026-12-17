# Own-line comment at the head of an angle-bracket assertion operand's left spine

An own-line comment inside the grouping parens the parser erases ahead of the leftmost
construct of an angle-bracket assertion's operand (`<T>(⏎// c⏎b⏎)()`). The operand's printer
hoists such a run ahead of the operand, so it lands right after the `>` — the gap
[`../type_assertion_expr_own_line_comment_prettier_divergence`](../type_assertion_expr_own_line_comment_prettier_divergence/)
pins, one shell deeper.

`unformatted_ours_paren_shell.svelte` is the parenthesized authoring; `input.svelte` is what
every cell reaches in ONE pass: the gap's own form, the comment on its own line leading the
operand on a continuation line. An operand that needs its own parens keeps them below the
comment, and a block comment takes the gap's inline form (`<T>/* c */ l.m`).

## Formatter divergence (`_prettier`) — multi-pass

Prettier glues the comment to `>` on its first pass (`<T>// c⏎b()`, `output_prettier.svelte`)
and moves it into the cast on its second, trailing the type (`<⏎T // c⏎>b()`, pinned in
`audit_signature.txt` and `audit_signature_paren_shell.txt`). tsv keeps it at the author's
position, leading the operand. See
[conformance_prettier_ts_comments.md](../../../../../docs/conformance_prettier_ts_comments.md)
§Comment relocation (Angle-bracket type assertion, own-line in a stripped shell).
