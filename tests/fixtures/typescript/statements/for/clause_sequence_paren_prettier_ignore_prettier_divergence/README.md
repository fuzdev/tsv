# clause_sequence_paren_prettier_ignore_prettier_divergence

A format-ignore directive on a line of its own ahead of the first operand of a **`for`-header**
value that is a **sequence**, with a line comment after its last operand
(`for (let i = ((⏎// prettier-ignore⏎a   +   b), c // c1⏎); ;)`).

The value prints as it does with a plain comment there
([clause_sequence_paren_leading_comment](../clause_sequence_paren_leading_comment_prettier_divergence/)):
the run ahead of the operand leads the pair the sequence prints, and the line comment stays inside
that pair. The directive is honored on its line, so the text it leads is frozen, with the comments in
any pair of its own.

**Prettier** throws `Comment "c1" was not printed` (`prettier_rejects.txt`): its ignore path
replaces the value with the source range and doesn't visit the comment past that range's end,
inside the pair.

See [conformance_prettier_ts.md §Prettier rejects valid input](../../../../../../docs/conformance_prettier_ts.md#prettier-rejects-valid-input)
and [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy).
