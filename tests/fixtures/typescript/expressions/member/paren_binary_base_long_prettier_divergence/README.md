# paren_binary_base_long_prettier_divergence

A parenthesized binary expression used as a member-access base, long enough that the parens must
break onto their own lines, whose left operand is itself a parenthesized binary.

tsv: breaks the parens and holds the operand chain together while it fits (`(\n\t(a && b) || c\n).toString()`)
Prettier: breaks the parens **and** splits the operand chain onto separate lines

| Case                                    | tsv                | Prettier             |
| --------------------------------------- | ------------------ | -------------------- |
| `((a && b) \|\| c).toString()` at 100   | inline             | inline               |
| `((a && b) \|\| c).toString()` at 101   | operand chain flat | one operand per line |
| `((a + b) / c).toString()`              | operand chain flat | one operand per line |
| `((a && b) ?? c).toString()`            | operand chain flat | one operand per line |
| `((a && b) \|\| c)!.toString()`         | parens hang        | welds `)!.toString()` onto the last operand |
| `((a && b) \|\| c)?.toString()`         | operand chain flat | one operand per line |
| `(a && b && c).toString()` (flat chain) | one operand per line | one operand per line |
| `((a && b) \|\| c)[0]` at 100          | inline             | inline               |
| `((a && b) \|\| c)[0]` at 101          | parens hang        | welds `)[0]` onto the last operand |
| `((a && b) \|\| c)?.[0]` at 100 and 101 | inline, then parens hang | inline, then welds `)?.[0]` |
| `((a && b) \|\| c)[key]`, base too long for `(…)[` | parens hang | welds `)[key]` onto the last operand |
| `((a && b) \|\| c)[key]`, base fits before `[` | brackets break | brackets break |
| `(a && b && c)[0]` (flat chain)         | parens hang, one operand per line | welds `)[0]` onto the last operand |
| `(a && { … } && c)[0]` (hugged object)  | parens hang        | welds `)[0]` onto the last operand |

## Reason

Design choice, and minimal breaking. Breaking the parens is what the width demands; splitting the
operand chain as well is a second break the width does not ask for. tsv takes only the break it
needs, so the chain still reads as one expression.

The rule is uniform along both axes Prettier varies on:

- **Operator family** — arithmetic, logical (`&&` / `||`), and nullish (`??`) bases take the
  identical shape. The alternative — a third layout for logical and nullish bases that welds the
  closing `).member` onto the last operand (`((a && b) ||\n\tc).toString()`) — matches neither tsv's
  own arithmetic shape nor Prettier's, so it is a shape with no constituency.
- **What follows the base** — a plain `.member`, a non-null `!.member`, an optional `?.member`, a
  computed `[k]` and an optional computed `?.[k]` all lay out identically. Prettier varies: it
  hangs the parens for `.` and `?.` but welds the closing `)` onto the last operand for `!.member`
  and for every computed lookup (`((a && b) ||\n\tc)[0]`). This is the same stance as
  `non_null_paren_base_long_prettier_divergence`, extended from call/await bases to binary ones.

A computed lookup still meets the never-break-before-`[` rule (`member/computed_paren_base_long/`):
while the base fits before the `[`, the brackets break and both formatters agree (`m`). Only a base
too long for that — any base before a numeric index, which never breaks its brackets, or a long base
before any key — reaches the parens, which hang here where Prettier welds.

A **flat** chain (`a && b && c`, no parenthesized operand) is not part of the divergence before a
`.member` — there is no nested operand to hold together, so both formatters break every operand. It
is pinned here as the boundary of the rule. Before a computed lookup the flat chain does diverge,
on the "what follows the base" axis alone: tsv hangs the parens as it does before `.member`, and
Prettier welds `)[0]` onto the last operand — with a hugged object operand too.

## Related

- `member/paren_base_trailing_long/` — a parenthesized **call** or `as`-cast base, where tsv matches Prettier.
- `member/non_null_paren_base_long_prettier_divergence/` — the same "layout is independent of `!`" stance for call/await bases.
- `typescript_specific/non_null/long/` — the other non-null layouts, none of which diverge.

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Parenthesized binary member base) and [§Print Width Philosophy](../../../../../../docs/conformance_prettier.md#print-width-philosophy).
