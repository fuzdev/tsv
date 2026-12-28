# clause_sequence_paren_leading_comment_prettier_divergence

A comment on its own line ahead of the first operand of a **`for`-header** value that is a
**sequence**, with a line comment after its last operand
(`for (let i = ((// c1⏎a = b), c // c2⏎); ;)`).

Both formatters print the first comment ahead of the pair the sequence prints. **tsv** opens
that pair and keeps the second comment inside it, on the operand's line. **Prettier** closes the
pair and floats the comment past the header's `;`.

## Reason

The `;` a `for` header's clause meets is a **clause separator**, so a line comment in the value's
shell has no terminator to defer past, and leaving the pair takes it out of the construct it was
written in. This is the rule of
[init_paren_line_comment](../init_paren_line_comment_prettier_divergence/), where the shell is
the author's; a sequence prints a pair of its own, and that pair stands in for the shell. Opening
the pair for the comment behind the operands does not change what the comment ahead of them
leads.

The run is everything ahead of the operand's own text: a comment in front of the author's pair and
one in each of several nested pairs lead the sequence's pair in the order written, also where the
pair closes inside the operand (`(// c26⏎a).b`). A block glued to the operand itself is that
operand's, and stays inside the pair. So does a `/** @type {T} */` comment, which casts nothing
there and would cast the sequence ahead of the pair
([clause_sequence_paren_jsdoc_cast](../clause_sequence_paren_jsdoc_cast_prettier_divergence/)).

Prettier also needs two passes: its first breaks the operands (`((a = b),⏎c); // c2`), pinned in
`audit_signature.txt` and, from the authorings with a pair around the operand, in
`audit_signature_operand_paren.txt`.

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Comment Position Philosophy and
[conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md) §Comment relocation.
