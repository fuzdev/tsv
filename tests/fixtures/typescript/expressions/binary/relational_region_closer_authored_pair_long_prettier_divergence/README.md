# relational_region_closer_authored_pair_long_prettier_divergence

The width half of [relational_region_closer_authored_pair](../relational_region_closer_authored_pair_prettier_divergence/): the pair is in the measured width, and stays whether the list, the element or the comparison breaks.

tsv: `{fn(⏎\ta < b,⏎\t(c > (d, eee…)) && f⏎)}`
Prettier: `{fn(a < b, c > (d, eee…) && f)}`

## Reason

**Semantic preservation**, as in the main fixture: a line break ends no type-argument list, so in the first four template expressions the stripped line is the generic call at any width, and `audit_signature.txt` pins prettier's second pass printing it. In the last three the `>` stands inside an arrow, where the stripped line still reads as two comparisons and prettier's second pass leaves it alone; the pair stays there because the rule follows the source, not what each closer would have read as.

The first template expression is exactly 100 columns and stays on one line; the second is one `e` longer, so its list breaks one element a line. Prettier's line is two columns shorter, so it keeps both on one line. In the third, the element is too wide and breaks behind its `&&`, after the pair. In the fourth, the comparison itself is too wide and breaks inside the pair, ahead of its `>` as every region-closing `>` does ([relational_region_inner_gt_break_long](../relational_region_inner_gt_break_long_prettier_divergence/)).

The last three pair the last argument's arrow itself. The arrow hugs the call as an unpaired one does, and the pair prints around it in each layout: on one line at 100 columns, with the body broken below the `=>` at 101, and around a returned object that breaks.

The script's `yield` operand is paired too. A bare binary operand that breaks already hangs inside a pair the printer adds, and the next pass reads that pair as the author's, so a kept pair takes the same form: `yield (⏎…⏎)` once the comparison breaks, flat inside its pair where it fits.

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "An authored pair around the closer").
