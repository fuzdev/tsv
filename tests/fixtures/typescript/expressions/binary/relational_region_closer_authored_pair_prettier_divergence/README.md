# relational_region_closer_authored_pair_prettier_divergence

A paren pair the author wrote around a node holding the `>` that may close an open type-argument region prints as written. Prettier strips the pair, and where a `(` or a template follows that `>`, its own next pass prints the line as a generic call.

tsv: `check(lo < hi, (max > (hi - lo) / 2) && ok)`
Prettier: `check(lo < hi, max > (hi - lo) / 2 && ok)`, which its second pass prints as `check(lo<hi, max>(hi - lo) / 2 && ok)`

## Reason

**Semantic preservation.** The comma is the type-argument separator, so without the pair the `<` of one element and the `>` of the next bound one list, and the `(` behind the `>` commits it: Svelte, whose expressions acorn-typescript reads under `lang="ts"`, compiles `check` called with ONE argument, the generic call `lo<hi, max>(hi - lo)` divided by two. The author's `(` stands where no list can hold it, so the line is the two tests as written. `audit_signature.txt` pins prettier's second pass printing the generic call wherever the stripped line is one.

This is the other end of the region [relational_sibling_authored_pair](../relational_sibling_authored_pair_prettier_divergence/) keeps the pairs of: from the element holding the `<` to the one holding the `>`, a pair around a node holding either prints if and only if the author wrote it. The rule asks nothing about what follows the `>`, so a pair that guarded nothing stays too (`fn(a < b, (c > d) && e)`), beside the bare spelling, which gains none. The cells:

- **Comma lists** — a call, `new`, an optional call, a method call, an array, a sequence, a template expression, `import()`'s options argument, and the last operand of a `for` header's init and of its update. The update cell with an assertion behind the `>` is the one where the pair decides acorn-typescript's reading. The script's cells take a bare name or an assertion as the follower because tsc rejects most of these lines as written when a `(` stands there, and prettier with it ([relational_region_closer_authored_pair_rejected_input](../relational_region_closer_authored_pair_rejected_input_prettier_divergence/)).
- **Bounds checks** — the realistic lines, in a template, a component property, an attribute and a block head.
- **Positions** — around the whole `&&`, on either side of a logical operator, nested pairs, a conditional's test and alternate, an arrow's body and the arrow itself, an assignment's value, a comparison whose own operand keeps a pair (`c > (d && e)`), and an element between others.
- **One comparison chain** — `a < b < (c >> (d, e))`, where the `>>` closes the region the two `<` open.

The controls strip a redundant pair where no region is open (`a <= b`, no `<`, a `>` ahead of the `<`), where the operator closes none (`>=`, a `>>` behind one `<`), and around an element between the two that holds neither (`c + d`).

## Variants

`unformatted_ours_compact` is the space-free authoring of every cell, `unformatted_ours_double_pair` writes the kept pairs doubled, and `unformatted_ours_redundant_pair` writes the controls with a pair.

The 100/101 boundary is [relational_region_closer_authored_pair_long](../relational_region_closer_authored_pair_long_prettier_divergence/), comments around the pair [relational_region_closer_authored_pair_comment](../relational_region_closer_authored_pair_comment_prettier_divergence/), and the cells whose stripped form prettier cannot reparse [relational_region_closer_authored_pair_shift](../relational_region_closer_authored_pair_shift_prettier_divergence/) and [relational_region_closer_authored_pair_regex_follow](../relational_region_closer_authored_pair_regex_follow_prettier_divergence/).

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "An authored pair around the closer") and [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §The dual-stable remainder, enumerated (item 8).
