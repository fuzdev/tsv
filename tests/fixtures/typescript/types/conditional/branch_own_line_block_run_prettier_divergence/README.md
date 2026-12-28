# branch_own_line_block_run_prettier_divergence

Two block comments behind a conditional type's `?` or `:`, each on a line of its own, join their
branch when the whole conditional fits on one line (`B extends C ? /* c1 */ /* c2 */ D : E`), as a single one does in both
formatters. Prettier keeps the lines of a run, which breaks the conditional
(`prettier_variant_each_own_line`); with the first comment on the operator's line it moves that one
ahead of the operator (`unformatted_ours_own_line`).

A conditional that breaks keeps each comment's line, and a blank line in the run breaks it, in both
formatters.

See [conformance_prettier.md §Authored breaks in value position](../../../../../../docs/conformance_prettier.md#authored-breaks-in-value-position)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
