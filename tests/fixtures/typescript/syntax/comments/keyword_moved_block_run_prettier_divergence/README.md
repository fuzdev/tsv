# keyword_moved_block_run_prettier_divergence

The gaps where Prettier moves a comment written on the keyword's line ahead of the keyword or keeps
an own-line run's lines: `as` and `satisfies`, a conditional type's `extends`, a type parameter's
`extends` and `=`, a type predicate's `is`, a tuple label's `:`, heritage clauses, and a module
source. Two block comments there join the operand's line behind the keyword
(`b as /* c1 */ /* c2 */ A`), on lines of their own too
(`unformatted_ours_own_line`, `unformatted_ours_each_own_line`).

The gaps where Prettier leaves the comments in place:
[keyword_own_line_block_run](../keyword_own_line_block_run_prettier_divergence/).

See [conformance_prettier.md §Authored breaks in value position](../../../../../../docs/conformance_prettier.md#authored-breaks-in-value-position)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
