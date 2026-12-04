# Nested check shell, block comment

A block comment inside the redundant paren shell around a **nested** conditional type's
check type (`T extends string ? B : (/* c */ Aaa) extends Bbb ? C : D`). Both formatters
strip the shell, which leaves the comment in the enclosing `?` / `:` branch gap, and both
settle on the same form — the comment laid out by that gap's rules, a glued multi-line block
leading the branch one level past the operator and an own-line single-line block collapsing
with it. The difference is the **pass count**: prettier's first pass still prints the comment
inside the nested test's `align(2)` (the multi-line block's closing line two columns in, the
own-line block breaking the branch open), and only its second pass, reading the shell-free
output, lands it in the gap. tsv reaches the fixed point in one pass, so
`unformatted_ours_check_shell` is a pass-count gap, pinned by
`prettier_intermediate_check_shell`, not a relocation.

The consequent's check-type shell takes the same rule; there prettier's first pass already
lands on the fixed point (the consequent's test has no `align(2)`).

The value-side twin is
[nested_branch_test_shell_comment](../../../expressions/ternary/nested_branch_test_shell_comment_prettier_divergence/).

See [conformance_prettier.md §Comment Position Philosophy](../../../../../../docs/conformance_prettier.md#comment-position-philosophy)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)
("Nested conditional test shell, block comment").
