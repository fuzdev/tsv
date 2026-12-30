# relational_sibling_arrow_body_pair_prettier_ignore_prettier_divergence

[relational_sibling_arrow_body_pair](../relational_sibling_arrow_body_pair_prettier_divergence/) with a `// prettier-ignore` on the comparison ahead of the arrow function's block body, or on the `>` behind it.

tsv: `fn(⏎\t// prettier-ignore⏎\t(f  &&  a < b),⏎\t() => { return (x, y); },⏎\tc > (d, e)⏎)`
Prettier: `fn(⏎\t// prettier-ignore⏎\tf  &&  a < b,⏎\t() => { return (x, y); },⏎\tc > (d, e)⏎)`, which its second pass reads as a call with the type arguments `a<b, …, c>`

## Reason

**Semantic preservation.** The directive freezes the comparison and not the arrow function behind it, so the body is still laid out: `return x, y;` gains its pair, `((x));` loses its own, and the line that ended the type-argument list is gone. The author's two comparisons would become one generic call.

No pair can be added in the frozen text, so it goes around all of it (`(f  &&  a < b)`, not `f  &&  (a < b)`), where it ends the list as well. The text keeps every byte. A pair the author wrote in it (`f  &&  (a < b)`) ends the list by itself, and none is added. Where the directive stands deeper in the element (`f =⏎// prettier-ignore⏎g  &&  a < b`), the pair is around what it freezes.

A frozen `>` prints what the author wrote behind it. The pair of `c  >  (d)` stays and lets the list end there, so the comparison ahead of the body takes its pair. Laid out by the printer the same operand is `c > d`, which ends no list.

`audit_signature.txt` pins prettier's second pass over its own output. The pair prettier prints around the assignment `f = …` is its style's, which tsv leaves out inside such a list.

## Variants

`unformatted_ours_bare` writes every cell without the pair, with the bodies as an author would write them.

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "A pair around the `<` ahead of an arrow function's block body") and [conformance_prettier_ignore.md](../../../../../../docs/conformance_prettier_ignore.md) §Format-ignore directive.
