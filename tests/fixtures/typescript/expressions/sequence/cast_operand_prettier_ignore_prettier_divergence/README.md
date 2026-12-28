# cast_operand_prettier_ignore_prettier_divergence

A format-ignore directive on a line of its own inside the pair of a sequence under `as` /
`satisfies`, ahead of the first operand (`(⏎// prettier-ignore⏎a   +   1, b⏎) as A`).

- **tsv** keeps the directive inside the pair, where it leads the sequence, and freezes the
  sequence.
- **Prettier** hoists the directive in front of the pair, onto the `=` line, and freezes the
  sequence on that pass only: the next one reformats it (`audit_signature.txt`).

The frozen text holds the pairs the author wrote around the first and the last operand (`a4`,
`a5`), each comment in them once. A directive inside a pair around the first operand (`a3`, in
`unformatted_ours_operand_paren`) joins the run ahead of that operand. A comment that is no directive (`b1`) freezes
nothing.

See [conformance_prettier_ignore.md §Format-ignore directive](../../../../../../docs/conformance_prettier_ignore.md#format-ignore-directive)
and [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
