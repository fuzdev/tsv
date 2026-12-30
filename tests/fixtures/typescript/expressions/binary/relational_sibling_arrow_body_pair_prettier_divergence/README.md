# relational_sibling_arrow_body_pair_prettier_divergence

A comparison ahead of an arrow function's block body, with a later sibling's `>` that a `(` or a template follows: tsv puts a pair around the comparison, whether or not the author did.

tsv: `fn((a < b), () => { return (x, y); }, e > (f, g))`
Prettier: `fn(a < b, () => { return (x, y); }, e > (f, g))`, which its second pass reads as a call with the type arguments `a<b, …, e>`

## Reason

**Semantic preservation.** Reading a type-argument list from the `<`, the type grammar takes the arrow function for a function type and its body for a type literal, and the list ends wherever a line of the body is no member. The author's `return x, y;` is none. The printer's own `return (x, y);` is one, a method signature, so the list runs on to the `>` and the `(` commits it, to tsc, to acorn-typescript and to tsv. A pair that strips (`((x));`) and a `;` that goes (`;x;`) do the same. The author's two comparisons would become one generic call.

The body's statements print by the rules they follow everywhere else, so the pair goes around the comparison instead, where it ends the list ahead of any body. It is there whatever the body holds, a body no rewrite touches (`const u = x;`) included, so an edit in the body never moves the line above it. `audit_signature.txt` pins prettier's second pass over its own output.

The cells cover a pair the printer adds in the body, one it strips, a `;` it drops, bodies that end the list by themselves (`g(h).k()`, an arrow function passed to a call or behind a conditional's `?`), an arrow function no call takes and a label's member of a pair (`x: (c).d`), a comparison at the end of an operand, two comparisons, a template, a grouping and an operand that opens on a pair behind the `>`, and the body in an array's element, an object's value and an operand.

No pair is added where no list commits: ahead of a name (`e > h`) but `as` and `satisfies`, which tsc reads as operators there, past an arrow function passed to a call outside an array, and where the `>` stands in a call's arguments, as a type ends at a call's `(`.

## Variants

`unformatted_ours_bare` writes every cell without the pair, with the body as an author would write it: bare arrow parameters, `return x, y`, `((x))`, `;x;` and `x: (c).d`.

Where tsc's parser throws on the line without the pair: [relational_sibling_arrow_body_pair_rejected_output](../relational_sibling_arrow_body_pair_rejected_output_prettier_divergence/).

See [conformance_prettier.md](../../../../../../docs/conformance_prettier.md) §Prettier bug index and [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "A pair around the `<` ahead of an arrow function's block body").
