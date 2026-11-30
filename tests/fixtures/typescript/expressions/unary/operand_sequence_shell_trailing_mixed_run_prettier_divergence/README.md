# Prefix operator's sequence operand: a line comment behind the last operand's shell block

The mixed-run cell of
[operand_sequence_shell_trailing_block](../operand_sequence_shell_trailing_block_prettier_divergence/):
the last operand's redundant pair holds a block and then a `//`
(`void (a, (b /* c1 */ // d1⏎))`).

- **tsv**: the run keeps together, inside the pair the operator prints, as the bare spelling
  `void (a, b /* c1 */ // d1⏎)` does.
- **prettier**: from the shell, splits the run at its fixed point, the block inside the
  operator's pair and the `//` past the `;` (`void ((a, b) /* c1 */); // d1`); the bare spelling
  it keeps as tsv does, except at `await`, where it relocates both past the `;`.

See [conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md) §Comment relocation.
