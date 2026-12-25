# relational_region_closer_authored_pair_rejected_input_prettier_divergence

[relational_region_closer_authored_pair](../relational_region_closer_authored_pair_prettier_divergence/) in a `<script lang="ts">`, with a `(` behind the closing `>`. tsv keeps the pair, as in a template. Prettier throws, since it parses a script with tsc's parser, which rejects the line as written.

tsv: `check(lo < hi, (max > (hi - lo) / 2) && ok);`
Prettier: `')' expected.`

## Reason

**Semantic preservation.** tsc's recovering list parse reads `(max > …` as the start of a parenthesized type and stops at the `>`, so it reports TS1005 on the author's line. acorn-typescript, and Svelte through it, read two comparisons, so the component compiles. Stripped of the pair, the line is one Svelte compiles as the generic call `lo<hi, max>(hi - lo)`. tsv accepts what Svelte accepts and prints the program it read. No prettier output exists to compare with; `prettier_rejects.txt` pins the throw.

The cells are the bounds checks, every comma list a statement can hold (a class heritage among them), a pair around an `await` operand inside the comparison's own, and one comparison chain (`a < b < (c >> (d, e))`).

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "An authored pair around the closer") and §Prettier rejects valid input.
