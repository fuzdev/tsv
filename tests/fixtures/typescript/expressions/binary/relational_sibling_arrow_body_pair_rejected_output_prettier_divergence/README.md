# relational_sibling_arrow_body_pair_rejected_output_prettier_divergence

[relational_sibling_arrow_body_pair](../relational_sibling_arrow_body_pair_prettier_divergence/) where the line without the pair is one tsc cannot read.

tsv: `fn((a < b), () => { return (c) => d; }, e > (f, g))`
Prettier: `fn(a < b, () => { return (c) => d; }, e > (f, g))`

## Reason

**Semantic preservation.** tsc's type-argument parse recovers from errors: once the printer pairs the parameter of `c => d`, strips the pair around it (`return (c => d)`) or pairs the sequence behind an `if`, the parse reads on through the body to the later `>`, the `(` there commits the list, and tsc rejects the line. In an array it reads on past a call's `(` too, so an arrow function that is a call's lone argument there (`[h.map(() => { return (x, y); })]`) and a function expression's body count as one, and behind a callee that prints like a parameter list (`(k, l)(…)`) a call's arguments do anywhere. A `<<` leads a function type's type parameters to it, and a regex behind the `>` commits the list as well. The argument of an `import(…)` is a type of its own: tsc reads that line as one generic call, and it is prettier's printer that throws on it. With the pair the list ends ahead of the body, and every parser reads the comparisons the author wrote.

Prettier throws on its own output, so its chain stops at `output_prettier.svelte` and no `audit_signature.txt` can follow it, the erroring pass F4b tolerates.

## Variants

`unformatted_ours_bare` writes every cell without the pair, with the body as an author would write it.

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Prettier bug index and [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "A pair around the `<` ahead of an arrow function's block body").
