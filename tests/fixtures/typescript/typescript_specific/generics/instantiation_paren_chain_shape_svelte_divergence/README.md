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
  `` (a?.b<c>)`` ``, `(a?.b<c>)[0]`. tsc ends the optional chain before the type arguments: its
  `ExpressionWithTypeArguments` carries no `OptionalChain` flag and wraps the chain
  (`a?.b`), so tsv emits `TSInstantiationExpression` over a `ChainExpression`.
  acorn-typescript puts the instantiation inside the chain, `ChainExpression` over
  `TSInstantiationExpression`.

Both formatters print every line as written; the two trees describe the same runtime
program (type arguments erase), so the difference is the wire alone. That holds while the
chain ends inside the pair the author wrote (`(a?.b<c>)[0]`, where acorn-typescript's chain
ends at the `)`). Past a line break the bare spelling `a?.b<c>⏎[0]` is two runtime programs —
acorn-typescript's chain short-circuits the subscript, tsc's does not — and no format fixed
point, since both formatters print tsc's reading as the paired line; its tree is pinned in
[`tests/instantiation_optional_chain_line_break_subscript.rs`](../../../../../instantiation_optional_chain_line_break_subscript.rs).

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections).
