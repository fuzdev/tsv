# Arrow return type predicate, comment in a pair down the type's right edge

A comment written last inside the redundant pairs of a type predicate's type
(`(a): a is ((C // x⏎)) => 1`, `(a): a is (A | (B // x⏎)) => 1`) stays in place inside the
author's outer pair, as it does in a return type that is no predicate
([return_type_nested_shell_comment](../return_type_nested_shell_comment_prettier_divergence/)).
A type a lone pair would turn into a function type's parameters (a name, a keyword type, a
type led by `{` or `[`) takes a tight pair of its own inside the outer one, as it does there
([return_type_param_shaped_shell_comment](../return_type_param_shaped_shell_comment_prettier_divergence/)).
`unformatted_ours_shell` → `input`.

tsv: `): a is (⏎\t(C) // x⏎) => 1`, `): a is (⏎\tA | B // x⏎) => 1`
Prettier: strips every pair. A `//` moves past the statement's `;`, and a block's line break
lands ahead of the `=>`, which is `[no LineTerminator here]` (ECMA-262 `ArrowFunction`):
acorn and tsv reject that form

## Reason

◆prettier_bug. The comment's line break is legal only inside a pair, and the predicate's
`is` changes nothing about what the `=>` behind the type allows, so the type takes the form
it takes without one. A comment that spans no line needs no pair (the `x11` cell).

See
[conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
(Arrow return type, comment in a shell down the type's right edge).
