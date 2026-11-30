# Prefix operator's sequence operand: the last operand's shell trailing block

A block comment written last inside a redundant grouping pair at the right edge of a
sequence's **last operand** (`void (a, (b /* c1 */))`), where the sequence is the operand of a
prefix operator. The author's pair strips; the comment sat at the last operand's right edge,
which the sequence's `)` now closes, so it trails that `)`, where the bare spelling
`void (a, b /* c1 */)` (`unformatted_bare`) has it. The operator keeps it inside a pair of its
own, as it keeps any comment trailing its operand.

- **tsv**: one pass, `void ((a, b) /* c1 */)`.
- **prettier**: its first pass prints the comment inside the sequence's pair
  (`void (a, b /* c1 */)`); the reparse reads it in that pair's trailing gap, and the next
  pass moves it out to `input.svelte`'s form, the same fixed point.

The call argument's and the statement header's twin is
[last_operand_shell_trailing_block](../../sequence/last_operand_shell_trailing_block_prettier_divergence/).

See [conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md) §Comment relocation.
