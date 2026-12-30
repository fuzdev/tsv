# Arrow return type, comment in a doubled pair down the type's right edge

A comment written last inside a doubled redundant pair that ends an arrow's return type,
where the pair is not around the whole type: a `keyof` or `unique` operand, a constructor
type's return type (`(a): keyof ((C /* x⏎ */)) => 1`), a union's or intersection's last
member, a conditional's false branch, an `infer`'s constraint, or a doubled pair around a
function type. The pair stays, opened around the comment, the form the single-pair spelling
`(a): keyof (C /* x⏎ */) => 1` takes (`unformatted_ours_shell` → `input`).

A `(` directly ahead of the `=>` reads as a function type's parameter list when the type in
it opens like a parameter, so a name there takes a tight pair of its own inside the outer
one, as it does as the whole return type
([return_type_param_shaped_shell_comment](../return_type_param_shaped_shell_comment_prettier_divergence/)).
A false branch that is itself a conditional takes the pair from a single authored one
(`x13`), which strips where no comment needs it. A union of one member prints as that member
and takes its form (`x18`, `x19`).

A pair the type needs whatever is in it already stands between the comment and the `=>`
(`A & (B | …) =>`), so nothing more is owed and the comment stays in the pair further in that
holds it (`x20`, `x21`).

Behind `keyof` or `unique` no parser reads the pair that way, and one is enough. A comment
that spans no line needs no pair, and both strip (the `x8` cell).

tsv: `): keyof (⏎\tC /* x⏎\t */⏎) => 1`
Prettier: `): keyof C /* x⏎ */ => 1`, a line break ahead of the `=>`, which is
`[no LineTerminator here]` (ECMA-262 `ArrowFunction`): acorn and tsv reject it. A `//` moves
past the statement's `;`

## Reason

◆prettier_bug. The comment's line break is legal only inside a pair, so a pair the author
wrote around it has to survive. How many the author wrote is no signal: the spellings are one
program and converge on one form.

See
[conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
(Arrow return type, comment in a shell down the type's right edge).
