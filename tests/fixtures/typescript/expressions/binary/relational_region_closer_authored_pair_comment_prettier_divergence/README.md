# relational_region_closer_authored_pair_comment_prettier_divergence

Comments around the pair [relational_region_closer_authored_pair](../relational_region_closer_authored_pair_prettier_divergence/) keeps, at each comma list whose last element holds it. Each comment prints once: a leading block on the side of the `(` its author wrote it, a bundler annotation ahead of the pair, a trailing comment behind the `)`.

tsv: `for (a < b, (/* k */ c > d); ;) {}`, `import(a < b, (c > d) /* k */)`
Prettier: `for (a < b, /* k */ c > d; ;) {}`, `import(a < b, c > d /* k */)`

## Reason

**Semantic preservation** — the main fixture's reason. The cells pin the placement, which is the one [relational_sibling_authored_pair_comment](../relational_sibling_authored_pair_comment_prettier_divergence/) pins for a pair ahead of the closer:

- a block leading the comparison stays inside the pair, after its `(`;
- a block ahead of the pair stays ahead of it;
- a block behind the pair stays behind it, ahead of the list's own closer or the `&&`;
- a `//` behind the pair ends the element's line, and the list breaks one element a line;
- a bundler annotation is a comment like any other: glued to a `(` it belongs to no token, so it prints ahead of the kept pair, where a bundler no longer applies it to the call inside. Prettier strips the pair and the annotation keeps its call.

The lists are a call, an array, an `import()`, a sequence, and a `for` header's init and update, whose last operand prints through an emitter of its own. The sequence has no cell for a block behind the pair: there the block leaves the statement (`(a < b, (c > d)); /* k */`).

## Variants

`unformatted_ours_inside_pair` writes the trailing comments before the pair's `)` and the annotations behind its `(`. tsv prints both outside the pair, as it does for a paired element ahead of the closer. Nothing separates the two places but the paren, so the move loses nothing but the annotation's effect.

See [conformance_prettier_ts.md](../../../../../../docs/conformance_prettier_ts.md) §TypeScript (Relational chain type-argument parens, "An authored pair around the closer").
