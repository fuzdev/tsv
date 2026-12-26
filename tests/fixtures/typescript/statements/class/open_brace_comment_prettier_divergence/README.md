# open_brace_comment_prettier_divergence

A comment trailing a class body's opening `{` on the same line (e.g.
`class C { // c` or `class C { /* c */`) is preserved on the `{` line.
Prettier relocates it to its own line as the first member's leading comment.

tsv: keeps the comment trailing `{` where the user placed it
Prettier: moves the comment down to its own line

```
// tsv                          // prettier
class C { // c1                 class C {
	a = 1;                             // c1
}                                  a = 1;
                                 }
```

## Reason

tsv treats user comment placement as intentional (see Comment Position
Philosophy). A comment the author parked after `{` is a trailing comment on
that line; relocating it to its own line is a syntactic-position move. tsv
preserves it in place, which is also idempotent in a single pass (Prettier's
relocation is its own canonical form). When the author instead writes the
comment on its own line, both formatters keep it there — the two positions are
dual-stable. An empty body (`class C { /* c */ }`) keeps the comment inline and
matches Prettier; only the expanding cases (a line comment after `{`, or
own-line content forcing a break) diverge.

This is the class-body member of the open-delimiter family, alongside the
sibling interface and enum body cases. Class members are printed in their own
loop (`build_class_body_doc`, `statements/class.rs`); it routes through the
shared `Printer::delimiter_line_comment_prefix` helper used by the object/array
literal, destructuring, block-body, `namespace`/`module`, type-parameter `<`,
and function/constructor-type `(` cases.

## Author blank after the pulled comment

An author blank line between the pulled comment and the first member **survives** — the pull
moves the comment's LINE, not its membership, and a blank between a comment and what follows
it is authorship. Prettier keeps it too, from its own un-glued placement, so this half is a
plain match: `variant_blank_after_comment.svelte` (Prettier's relocated form) is dual-stable
under tsv, and the blank case in `input.svelte` is the same blank read from the authored
shape.

A blank *above* the comment is a different question and stays erased in both — it sits
against the delimiter, where every bracket drops it. That control is in `input.svelte` too.

A stray `;` alone on the line below the pulled comment prints nothing, and its line is no blank
one (`unformatted_ours_stray_semi.svelte`).

Dropping the blank here, on the reading that a blank directly under a container's
opening line is that container's **leading-gap** blank, is the wrong reading; the derivation —
and why the answer is one value for the whole delimiter family —
is in [comments.md](../../../../../../docs/comments.md) §The delimiter-line question.

See [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
