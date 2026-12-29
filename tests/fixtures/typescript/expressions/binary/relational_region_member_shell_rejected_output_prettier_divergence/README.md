# relational_region_member_shell_rejected_output_prettier_divergence

[relational_region_member_shell](../relational_region_member_shell_prettier_divergence/) where the stripped line is one tsc cannot read: the pair around the member's object stays.

tsv: `const x1 = [a < b, , (c).d > (e, f)];`
Prettier: `const x1 = [a < b, , c.d > (e, f)];`

## Reason

**Semantic preservation.** With the pair gone, tsc's list parse runs from the `<` with error recovery, past what no type holds — an elided element (`x1`), an index under a `<<` (`x2`) — to the later `>`, whose `(` commits the list, and tsc rejects the line; acorn-typescript and tsv read the comparisons. Written with the pair, `(c)` is a parenthesized type no `.` can follow, which ends the list, and every parser reads the two comparisons the author wrote. A pair around an object that is no name strips here too, where tsc rejects the line without it (`[a < b, [(new C()).d], e > (f, g)]`).

A superclass that opens on a `(` keeps two pairs, the one around the whole and the one it opens on (`x3`): tsc's recovery reads `extends (f)` in `...class extends (f)(h) {}` as a conditional type's head, so neither alone is enough.

tsc reads what a `<<` leads as a function type's type parameters, a name each, and a `(` among them as that type's parameter list, so a shell alone does not end the list there: the pair around the whole member stays with it (`x4`), as does one around a name (`x5`), wherever in its element the `<<` stands (`x6`). An angle-bracket assertion's `>` closes such type parameters, so the pair behind it stays too (`x7`).

The pair a comparison takes under another opens on the pairs around its operands' objects, and those stay in it, written with the outer pair (`x8`) or without (`(k.z < c.d) > (f, g)` is the line tsc rejects).

Prettier throws on its own output, so its chain stops at `output_prettier.svelte` and no `audit_signature.txt` can follow it — the erroring pass F4b tolerates.

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Prettier bug index and [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "An authored pair around a member's object").
