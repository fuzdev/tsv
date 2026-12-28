# keyword_own_line_block_run_prettier_divergence

Two block comments between a keyword and its one operand, or between a type annotation's `:` and its
type, join the operand's line (`await /* c1 */ /* c2 */ a`), whether the second has a line of its own
(`unformatted_ours_own_line`), both do (`unformatted_ours_each_own_line`), or the author left blank
lines around them (`unformatted_ours_blank`). It is the rule a single own-line block takes, applied
to each comment of the run: a block can print inline, so its line break is layout.

Prettier joins a single own-line block at these gaps too, over two passes, but keeps the lines of a
run, and its blank lines (`prettier_variant_own_line`, `prettier_variant_blank`).

The operand of a prefix unary operator (`typeof`, `void`, `delete`, `!`) is not one of these gaps: an
own-line comment there opens a paren pair around the operand, in both formatters
(`typeof (⏎/* c1 */⏎/* c2 */⏎a⏎)`).

A line comment still keeps its line, and so does a multi-line block the author broke after.

See [conformance_prettier.md §Authored breaks in value position](../../../../../../docs/conformance_prettier.md#authored-breaks-in-value-position)
and [conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation).
