# operand_operator_line_comment_first_gap_prettier_divergence

A line comment in a binary chain's **first** operand→operator gap
(`a // c\n?? b`), in the positions whose chain takes a continuation indent: an
all-hug `=` value (`b // c\n?? [1]`), a call argument, a cast operand, a
parenthesized operand, an array element, an expression statement. Covers
`??`, `&&`, `||`, `+` and a relational `>` heading an all-hug chain.

**tsv**: keeps the comment trailing the first operand and drops the operator
into the continuation indent, the column every later forced-down operator of
the chain takes:

```
const a = b // c
	?? [1];
fn(
	a // c
		+ b +
		d
);
```

**Prettier**: relocates the comment past the operator (or, for an all-hug
chain, past the statement's `;`):

```
const a = b ?? [1]; // c
fn(
	a + // c
		b +
		d
);
```

## Reason

The comment position is the cataloged keep-position divergence for this gap
(the sibling [operand_operator_line_comment](../operand_operator_line_comment_prettier_divergence/)).
What this fixture pins is the column of the operator the comment forces down.
A line the comment forces open is part of the continuation, so it is indented
like the continuation's other lines; landing it at the chain's own column read
as a new statement (`const a = b // c\n?? [1];`) and put the first gap's
operator one level left of the second gap's. An all-hug chain is otherwise
flat, so the forced line asks for the indent on its own; prettier indents a
hugged link that a comment breaks the same way
([inline_all_comment](../../logical/inline_all_comment/)). A comment in a later gap
alone asks for it too.

The controls at the end are flat-style positions (a declarator or `=` value
that breaks after the operator, an arrow body, a condition, a `return`), where
the continuation shares the head's column and nothing moves.

See [conformance_prettier_ts_comments.md](../../../../../../docs/conformance_prettier_ts_comments.md) §Comment relocation
("Binary operand to operator line comment").
