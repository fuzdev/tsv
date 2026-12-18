# Optional chains with typed calls — Svelte Divergence

A typed call in an optional chain — after an earlier optional link (`a?.fn<T>()`), with the `?.` directly before its type arguments (`fn?.<T>(a)`, `a.fn?.<T>(b)`, `a?.fn?.<T>(b)`), and with a call as its callee (`g()?.<T>()`) — against the guards that carry no optional link (`a.fn<T>(b)`, `a.fn<T>()?.b`). Both formatters agree; the parse is the divergence.

## Why tsv Differs

acorn-typescript marks the **callee** of an optional call with type arguments optional too
(`a.b?.<T>(x)` → the `MemberExpression` `a.b` reads `optional: true`; an `Identifier` callee
gains an `optional: true`). Only the call is optional — the `?.` is its own — and Svelte's
compiler prints the flag, compiling `a.b?.<T>(x)` to `a?.b?.(x)`, which short-circuits on a
nullish `a` where the source throws. tsv writes each node's own `optional`
(`expected_ours.json`; acorn-typescript's tree is `expected_svelte.json`).

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections) (The callee of an optional call with type arguments).
