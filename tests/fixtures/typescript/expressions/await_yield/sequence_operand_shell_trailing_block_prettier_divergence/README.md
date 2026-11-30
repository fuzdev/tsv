# `await` / `yield` sequence operand: the last operand's shell trailing block

The twin of
[operand_sequence_shell_trailing_block](../../unary/operand_sequence_shell_trailing_block_prettier_divergence/)
at `await`, `yield` and `yield*`.

- **tsv**: the comment trails the sequence's `)`, inside the pair the operand's trailing comment
  takes: `await ((a, b) /* c1 */)`, the bare spelling's form (`unformatted_ours_bare`), in one
  pass.
- **prettier**: strips the pair around the comment and relocates it past the operand, behind
  the `;` at a statement's end (`await (a, b); /* c1 */`).

Only a sequence operand takes the pair: a conditional, an assignment or an arrow body keeps
the comment in the pair it already prints (`await (a ? b : c /* c15 */)`).

See [conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md) §Comment relocation.
