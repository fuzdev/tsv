# annotation_leading_block_prettier_divergence

A block comment between `:` and the type in a property signature has two
authored-intentional stable positions, and both formatters preserve each
when given as input:

- Form A (inline, canonical input): `a: /* block */ X;`
- Form B (before the `:`, dual-stable): `a /* block */: X;`

Prettier normalizes the unstable layouts a user gets by breaking the line
around the comment to form A as tsv does, but one of them takes it two passes:

- Input C — `a: /* block */\n  X;` (block on `:` line, type on next): both
  formatters → form A, in one pass (`unformatted_block_on_colon_line`).

- Input D — `a:\n  /* block */\n  X;` (block fully on its own line):
  - tsv: → form A, in one pass
  - prettier: → form C first (`a: /* block */\n  X;`, captured as
    `prettier_intermediate_block_own_line.svelte`), then form A on its
    second pass.

## Reason

Form A and form B express different user intent — block annotating the
**value** vs block annotating the **key**. Both formatters respect that
intent when the input is unambiguous.

Both formatters land on form A for every ambiguous input; the divergence
left is prettier's extra pass from input D.

Reason: Comment normalization (stable quirks). See
[conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md)
§Comment normalization (stable quirks).
