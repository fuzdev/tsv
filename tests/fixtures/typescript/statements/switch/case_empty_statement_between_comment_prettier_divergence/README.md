# case_empty_statement_between_comment_prettier_divergence

A `case` whose body is only stray semicolons prints as its label, and a comment on the line of
one of them trails the label
([case_empty_statement_comment](../case_empty_statement_comment/), a plain match). Three authorings
of that body differ:

- **A block with a `;` on each side** (`case 1: ; /* c */ ;`), or ahead of the only `;`
  (`case 1: /* c */ ;`). tsv keeps it behind the `:`, where it was written (`case 1: /* c */`).
  Prettier attaches it to the test and prints it ahead of the `:` (`case 1 /* c */:`), as it does
  for a comment there in a case with a body
  ([case_colon_comment](../case_colon_comment_prettier_divergence/)). A `default` has no test to
  attach it to, so both formatters keep it behind the `:`.
- **A line comment on each of two `;` lines.** A `//` ends its line, so tsv trails the first and
  gives the second a line of its own. Prettier joins them (`case 1: // c1 // c2`), which makes
  the second comment text inside the first. A block on the second line it prints ahead of the
  `//` (`case 1: /* c2 */ // c1`).
- **A comment on a line of its own ahead of the `;`, and one behind it**
  (`case 1:⏎// c1⏎; // c2`). tsv keeps each on its line, in order. Prettier joins two line
  comments, and prints two blocks in reverse.

A blank line the author wrote between two comments stays in both formatters, though the last
`;` of the body stands past the second comment (`a9`).

All forms are stable in both formatters, so the divergence is in normalization:
`unformatted_ours_semicolons` holds the authorings and `variant_before_colon` is what prettier
makes of them.

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
