# Comma siblings whose printed form would spell a type-argument list — Svelte Divergence

**A known over-rejection, not a sanctioned reading.** Every line of `input.svelte` is two
comparisons in comma siblings to **tsc and to acorn-typescript alike** —
`expected_svelte.json` is the canonical tree — and tsv rejects it.

A `<` in one sibling and a `>` ahead of a `(` in a later one are a type-argument list
only where the tokens between them spell one. The lookahead grades the list's first
argument and matches delimiters past its first `,`, so the parser tries the list from a
checkpoint and, where the type grammar stops past that separator, rewinds and reads the
`<` as the operator
([relational_sibling_value_tail](../relational_sibling_value_tail/)). That fallback is
**refused where the printer's own rewrite of the abandoned tokens could complete the
list**, which is read off where the type grammar stopped:

- **at a `=>` past another, right behind a `)`** — inside an arrow function's block body,
  which the type grammar read as a function type returning a type literal. tsc takes a `=>`
  behind a signature's parameters for a mistyped `:` and reads on: it reads this line as two
  comparisons, and rejects the same one with `k();` for `h.k();`. At any other `=>` in a body
  the line is two comparisons to tsv too, as the pair the printer puts around the first ends
  the list ahead of the body
  ([relational_sibling_arrow_body_pair](../relational_sibling_arrow_body_pair_prettier_divergence/)).
  There, and at the `.` below, three bodies are still refused: one with a `>` that may not be the
  list's own ahead of it, one with a format-ignore directive ahead of the first comparison in
  the module item or of the second past the body, as a frozen spread takes no pair, and one in a
  list inside another `<`'s (pinned in the test, not here);
- **at a `<` right behind a `)`** — a paren shell the printer strips, where the name left
  bare takes the list behind it: `(c) < d >> (e, f)` prints as `c < d >> (e, f)`, a nested
  list closed with the outer one. A pair ahead of any other token is no refusal
  (`fn(a < b, (c & d) !== 0 && e > (f, g))` is two comparisons), nor is one the printer
  keeps ahead of a `<<`, where it is the operand's whole text so far
  ([relational_sibling_kept_pair_shift](../relational_sibling_kept_pair_shift/)); behind a `|`
  or a `&`, or doubled, it is still refused;
- **at a `.` right behind a paren shell** that the printer may strip — between the two
  comparisons it keeps the pair around a member's object
  ([relational_sibling_value_tail_member_shell](../relational_sibling_value_tail_member_shell_prettier_divergence/)),
  but not in an arrow function's block body, where `x: (c).d` prints as `x: c.d`, a type
  literal's member, and which is refused in those three bodies alone, nor where a type-cast
  comment ahead of it would make the pair a cast. And
  behind a `<<` with a name alone for its right operand (`fn(a << b, (c) < d, (e).f > (g, h))`)
  the printed line can be one tsc rejects. A
  `)` that closes a call is no shell (`fn(a < b, () => { g(h).k(); }, e > (f, g))` is two
  comparisons);
- **at a `[` or a `<` past a line break** — the break ends a type, and the printer folds
  it: `c⏎[d]` prints as `c[d]`, an indexed access type, and `c⏎<d>` as `c<d>`, a
  reference with its own argument list.

Each rewritten line is one every parser reads as another program, so the rejection is
loud where the alternative is silent. It is also wider than the hazard: it asks where
the list stopped, and never whether the rewritten tokens would in fact reach the `>` or,
that `<<` aside, whether the printer strips this pair, so
`fn(a < b, (h /** @type {T} */), (c | d).e, f > (g, h))` is rejected with the rest. A list that
stops at the first `=>` it meets is no refusal: between the two comparisons the printer keeps an
arrow function's lone parameter written bare, so
`fn(a < b, c => c > (d - e) * 2)` prints as written
([relational_region_arrow_param_pair](../relational_region_arrow_param_pair_prettier_divergence/)).

**Authoring around it.** Nothing between the two tokens has to change: write the first
comparison from the other side (`fn(b > a, (c) < d >> (e, f))`), or hoist either comparison
into a variable (`const lt = a < b; fn(lt, (c) < d >> (e, f))`). A pair around the first
comparison (`fn((a < b), (c) < d >> (e, f))`) is retained by the comma-list owner and keeps
the two comparisons apart.

`tsv_rejects.txt` pins tsv's own error on the first line, and every line is pinned on its
own by `a_tail_the_printer_would_complete_stays_rejected` in
[tests/type_arguments_tail_fallback.rs](../../../../../type_arguments_tail_fallback.rs).

Because the canonical parser accepts the input, the rejection cannot be an
`input_invalid_*` fixture (which requires both parsers to reject), and with no accepted
parse there is nothing for a formatter to claim — hence no `expected.json` and no
format-claim siblings.

See [conformance_svelte_ts.md](../../../../../../docs/conformance_svelte_ts.md) §TypeScript
Corrections (a type-argument list tried past its first separator).
