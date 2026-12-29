# relational_sibling_value_tail_member_shell_prettier_divergence

[relational_region_member_shell](../relational_region_member_shell_prettier_divergence/) where the pair around a member's object stands in an element past the first `,`: the type grammar, reading the list from the `<`, stops at the `.` behind the pair, so the line is comparisons, and the pair stays.

tsv: `check(lo < hi, (x).y, max > (lo + hi) / 2)`, `fn(a < b, (c).d > (e, f))`
Prettier: `check(lo < hi, x.y, max > (lo + hi) / 2)`, which its second pass prints as `check(lo<hi, x.y, max>(lo + hi) / 2)`

## Reason

**Semantic preservation.** `x.y` is a qualified name, a type, so with the pair gone the `<` and the later `>` bound a type-argument list and the `(` behind the `>` commits it, to tsc, to acorn-typescript and to tsv. No `.` follows a parenthesized type, so the kept pair ends the list where the author's did. `audit_signature.txt` pins prettier's second pass over its own output.

The cells stand in the positions a type grammar enters on its way to the `.` — an operand of `|`, an array, an object literal, an index, a template and an arrow's expression body — and past an arrow's block body, beside a longer tail behind the pair, a comment in it, and a JSDoc cast's own pair.

Where a later token already ends the type (`(c).d()`), the bare and the paired spelling read the same, and each authoring is its own fixed point. A pair the object needs stays as everywhere, a number's included: `5..toFixed()` prints as `(5).toFixed()`, which reads back as written.

Behind a `<<` the printer leaves out a pair around an object once an earlier pair strips. A plain `<` further on opens a list of its own, so there each pair stays: `fn(a << 1, (b) < c, (e).f > (f, g))` prints as `fn(a << 1, b < c, (e).f > (f, g))`.

A pair like it inside an arrow function's block body, which the printer strips, is refused: [relational_sibling_value_tail_refused](../relational_sibling_value_tail_refused_svelte_divergence/).

## Variants

`unformatted_ours_redundant_shell` writes a second pair around the first, a line break ahead of the `.`, the comment behind the object inside the pair, and the number bare.

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "An authored pair around a member's object") and [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §The dual-stable remainder, enumerated (item 8).
