# super_head_prettier_divergence

A member chain on `super` that breaks: tsv keeps the first member on `super`'s line — a
`.fn` or a computed `[k]` — as a `this` head keeps it in both formatters; prettier breaks
after the bare keyword.

- **tsv**: `const a = super.fn()⏎\t.then((x) => x.c())⏎\t.then((y) => y.d)⏎\t.catch(…);`
- **Prettier**: `const a = super⏎\t.fn()⏎\t.then((x) => x.c())⏎\t.then((y) => y.d)⏎\t.catch(…);`

Prettier's `printMemberChain` merges the head with the first group only for a
`ThisExpression` or an `Identifier` head (`shouldNotWrap`, `print/member-chain.js`). The
fixture pins the declarator, the statement, an assignment, an argument of an argument, a
property, a computed lookup and a return, beside the `this` head both formatters merge and a short `super`
chain both keep on one line.

## Reason

Design choice: `super . IdentifierName` and `super [ Expression ]` are the two forms of one
production of the grammar (ecma262 `SuperProperty`), and `super` has no value of its own — it cannot stand alone as an
expression. A line holding only `super` splits a single syntactic unit and holds nothing the
program could evaluate.

See [conformance_prettier_ts.md §TypeScript](../../../../../../../docs/conformance_prettier_ts.md#typescript) (`super` member-chain head).
