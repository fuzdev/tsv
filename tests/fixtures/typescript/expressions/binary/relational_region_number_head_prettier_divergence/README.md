# relational_region_number_head_prettier_divergence

A number that heads a chain behind a `>` that may close a type-argument region: tsv prints it bare, with a point of its own where the chain's `.` would be read as the decimal point.

tsv: `fn(a < b, c > 1..toFixed())`
Prettier: `fn(a < b, c > (1).toFixed())`, which its second pass reads as the generic call `a<b, c>(1).toFixed()`

## Reason

**Semantic preservation.** `1.toFixed()` is no expression, so both formatters put the number in a pair: `(1).toFixed()`. Behind a `>` in a list an earlier sibling's `<` opened, that `(` commits the type arguments, to tsc, to acorn-typescript and to tsv, and the author's two comparisons become one generic call. The number has a spelling that needs no pair, `1..toFixed()`, so tsv prints that one there.

Only an integer ahead of a plain `.` needs the point. A fraction, an exponent or a radix completes the number (`1.5.d`, `1e3.d`, `0x1f.d`), and a `!`, a `?.` or a `[` is no decimal point (`1!.d`, `1?.d`, `1[0]`). Prettier writes the number bare behind the `>` ahead of a `!`, as it does everywhere.

**A pair the author wrote stays**, as around any other operand behind such a `>`: `a < b && c > (1).d` and `a < b && c > 1..d` are both fixed points. No list can be read there, and either spelling is the same program: the rule keys on which regions are open, a deliberate superset, so it reaches such a `>` too, and prettier pairs the bare number. Everywhere else the pair prints as in prettier: outside a region, at an element's own head, and past an operator behind the `>`.

## Variants

`unformatted_ours_spellings` writes the same numbers in other ways: a space ahead of the `.` (`1 .d`), a trailing point (`1.!.d`), and spellings the number's own rules rewrite (`1.50`, `.5`, `1.E+3`, `1.e0`, `0X1F`).

The regions a `<<` opens, where tsc rejects the pair: [relational_region_number_head_rejected_output](../relational_region_number_head_rejected_output_prettier_divergence/).

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Prettier bug index and [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "A number behind the `>`").
