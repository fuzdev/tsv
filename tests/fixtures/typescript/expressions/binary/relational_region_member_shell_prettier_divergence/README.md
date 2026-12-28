# relational_region_member_shell_prettier_divergence

From a comma-list element holding a `<` to a later element holding a `>` that may close the type-argument region the `<` opens, a paren pair the author wrote around a member's object stays where that object, stripped, is the head of a type. Prettier strips it, and its own next pass prints the line as a generic call.

tsv: `fn(a < (c).d, e > (f, g))`, `fn(a < b, !(c).d, e > (f, g))`
Prettier: `fn(a < c.d, e > (f, g))`, which its second pass prints as `fn(a<c.d, e>(f, g))`

## Reason

**Semantic preservation.** A comma is the type-argument separator, and `c.d` is a type, a qualified name. With the pair gone the `<` in one element and the `>` in a later one bound a type-argument list, and the `(` behind the `>` commits it: tsc, acorn-typescript and tsv all read `fn(a < c.d, e > (f, g))` as `fn` called with ONE argument, the instantiation `a<c.d, e>` called with `(f, g)`. Written with the pair, `(c)` is a parenthesized type that no `.` can follow, the list cannot be read, and every parser reads the two comparisons the author wrote. `audit_signature.txt` pins prettier's second pass over its own output.

The rule keeps a pair, and adds one in a single case, below. It asks of the source only whether the author wrote the pair; the region is the parser's flag on the later `>`, as for the other pairs of the family, and what follows that `>` is not read. The cells:

- **The object** — a name and a path of them. `null` keeps its pair too, pinned in `tests/relational_sibling_authored_pair.rs`: tsv refuses the bare `a < null.d` prettier prints. Any other ends the type at the `.` behind it with the pair or without (`this.d`, `h(c).d`, `c!.d`), so its pair strips.
- **Positions** — in the `<` element itself, right of its `<`; in an element of its own between the two comparisons, behind a prefix operator, in an arrow body, an operand and a nested call; and ahead of an index.
- **The tail behind the pair** — a longer member path, an index and a call.
- **A comment** — written in the pair, it stays in it, ahead of the object and behind it. Ahead of the pair, a `/** @type {T} */` would make it a cast. Behind it, ahead of a `[`, one that ends its line would leave the `[` on the next, where no type runs on to it and tsv refuses the list.
- **Carriers** — `new`, an optional call, a method call, an array, a sequence statement, a template expression and a `for` header; the three template cells below the script are the same rule in an expression island, an attribute value and an `{#if}` head.
- **The follower** — a template, where the stripped line is a generic call too, and a bare name, where it is none and the kept pair is harmless, the cost of a rule keyed on open regions.

One pair is added. No type runs on to a `[` on the next line either, so `a < c.d⏎[0]` is a comparison for every parser until the member chain folds the break; the pair around the comparison (`(a < c.d[0])`) keeps it one.

A pair ahead of a `?.` or a call's `(` strips, as do a second pair around the first and one around a superclass (the superclass that keeps its pair is in the rejected-output fixture below). So does one directly behind the closing `>` (`e > (c).d`), whose `(` would commit the list where the author's line held it off some other way, and two around an object behind a `<<`, where the one the rule would keep opens a parameter list the author's two did not. A comment ahead of the pair a superclass opens on prints ahead of the superclass's own pair, where the reparse reads it. Outside a region there is no such pair, and a comment a token binds stays beside it (`/* @__PURE__ */` on the call it annotates). A `new` callee takes the one pair around the whole that `new` needs, and the object an arrow body opens on the one pair that body needs. The controls strip the pair outside a region (no closer, `a <= b`, a nested call); a pair the object needs stays anywhere, and a sequence prints its one pair behind a `typeof` too.

## Variants

`unformatted_ours_redundant_shell` writes each control with the pair (`fn(a < b, (c)?.d, e > (f, g))`, `fn(a < (c).d)`, `fn(a <= (c).d, e > (f, g))`, …); tsv strips each — the half a rule keeping every authored pair would fail. Its broken `a < c.d⏎[0]` is the fold that adds a pair.

The cells whose stripped form prettier cannot reparse are [relational_region_member_shell_rejected_output](../relational_region_member_shell_rejected_output_prettier_divergence/); the same pair behind `typeof` or a unary `-` is [relational_region_prefix_shell](../relational_region_prefix_shell_prettier_divergence/).

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "An authored pair around a member's object") and [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §The dual-stable remainder, enumerated (item 8).
