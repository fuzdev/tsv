# Instantiation shape: a parenthesized `new` callee, an optional chain — Svelte Divergence

Two places where acorn-typescript hangs a bare instantiation expression's type
arguments on a different node than tsc's parser does. tsv's wire follows tsc.

- **A parenthesized `new` callee** — `new (a<b>)()`, `new (a.b<c>)()`,
  `new ((a?.b)!<c>)()`. tsc reads the instantiation inside the parens as the callee
  (`NewExpression` → `ParenthesizedExpression` → `ExpressionWithTypeArguments`), so tsv
  emits `callee: TSInstantiationExpression` and no `typeArguments` on the `new`.
  acorn-typescript lifts the list out of the parens onto the `NewExpression`
  (`callee: a`, `typeArguments: <b>`) — the shape of the unparenthesized `new a<b>()`.
- **An optional chain under a bare instantiation** — `a?.b<c>`, `new (a?.b<c>)()`,
  `` (a?.b<c>)`` ``. tsc ends the optional chain before the type arguments: its
  `ExpressionWithTypeArguments` carries no `OptionalChain` flag and wraps the chain
  (`a?.b`), so tsv emits `TSInstantiationExpression` over a `ChainExpression`.
  acorn-typescript puts the instantiation inside the chain, `ChainExpression` over
  `TSInstantiationExpression`.

Both formatters print every line as written; the two trees describe the same runtime
program (type arguments erase), so the difference is the wire alone.

See [conformance_svelte.md §TypeScript Corrections](../../../../../../docs/conformance_svelte.md#typescript-corrections).
