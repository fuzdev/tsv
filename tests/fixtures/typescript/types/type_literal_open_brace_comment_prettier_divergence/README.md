# type_literal_open_brace_comment_prettier_divergence

A comment trailing a type literal's opening `{` on the same line (e.g.
`type A = { // c` or `type A = { /* c */`) is preserved on the `{` line.
Prettier relocates it to its own line as the first member's leading comment.

tsv: keeps the comment trailing `{` where the user placed it
Prettier: moves the comment down to its own line

```
// tsv                          // prettier
type A = { // c1                type A = {
	a: number;                         // c1
};                                 a: number;
                                 };
```

## Reason

tsv treats user comment placement as intentional (see Comment Position
Philosophy). A comment the author parked after `{` is a trailing comment on
that line; relocating it to its own line is a syntactic-position move. tsv
preserves it in place, which is also idempotent in a single pass (Prettier's
relocation is its own canonical form). When the author instead writes the
comment on its own line, both formatters keep it there — the two positions are
dual-stable.

The rule is the object literal's
([open_brace_comment](../../expressions/objects/open_brace_comment_prettier_divergence/)):
a line comment after `{` stays on its line, and so does a block comment after
`{` whose first member is on a later line — the literal keeps its authored
expansion, so it breaks anyway. The comment counts toward the `{` line's
width there: past the print width the site breaks where it
can (an alias after `=`), or the comment overflows
([callback_sole_param_open_brace_block_comment_long](../../expressions/calls/callback_sole_param_open_brace_block_comment_long_prettier_divergence/)). A block with
the first member beside it on the `{` line (`type V = { /* c17 */ v: number; w: string }`)
is unchanged and matches Prettier; the own-line block forms live in the
non-divergent sibling
[type_literal_open_brace_comment](../type_literal_open_brace_comment/), also
a match. Interface, class, enum, block and namespace bodies, and a mapped
type, keep moving a lone `{`-line block below the `{`, as Prettier does ([body_open_brace_block_comment](../../syntax/comments/body_open_brace_block_comment/)).

The rule holds at every type-literal position: an alias, a variable and a
return-type annotation, a nested member's type, a type argument, an
intersection member, and a hugged sole parameter (where Prettier also
collapses the authored expansion —
[conformance_prettier_ts.md](../../../../../docs/conformance_prettier_ts.md)
§Hugged sole-parameter object type). The union-member and parenthesized-intersection
alignment rendering takes the same rule
([aligned_object_open_brace_comment](../aligned_object_open_brace_comment_prettier_divergence/)).
`unformatted_ours_glued_spacing` glues each comment to its `{`; tsv writes the
one space. `unformatted_ours_multiline_block_glued_member` writes the first
member behind a multi-line block's `*/`; tsv puts it on a line of its own, as
the object literal does. `variant_multiline_block_glued_member` is prettier's form of it,
the comment moved below the `{` with the member still behind its `*/`: stable in
both.

## Author blank after the pulled comment

An author blank line between the pulled comment and the first member **survives** — the pull
moves the comment's LINE, not its membership, and a blank between a comment and what follows
it is authorship. Prettier keeps it too, from its own un-glued placement, so this half is a
plain match: `variant_blank_after_comment.svelte` (Prettier's relocated form) is dual-stable
under tsv, and the blank case in `input.svelte` is the same blank read from the authored
shape.

A blank *above* the comment is a different question and stays erased in both — it sits
against the delimiter, where every bracket drops it. That control is in `input.svelte` too.

Dropping the blank here, on the reading that a blank directly under a container's
opening line is that container's **leading-gap** blank, is the wrong reading; the derivation —
and why the answer is one value for the whole delimiter family —
is in [comments.md](../../../../../docs/comments.md) §The delimiter-line question.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
