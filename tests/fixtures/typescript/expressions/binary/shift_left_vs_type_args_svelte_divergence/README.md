# `<<` as a shift against `<` `<` opening type arguments — Svelte Divergence

`<<` is the left-shift operator in expression position and splits into `<` `<` when type arguments open with a generic function type. Both formatters agree; the parse is the divergence, through its `fn?.<<T>(v: T) => void>()` row.

## Why tsv Differs

acorn-typescript marks the **callee** of an optional call with type arguments optional too
(`a.b?.<T>(x)` → the `MemberExpression` `a.b` reads `optional: true`; an `Identifier` callee
gains an `optional: true`). Only the call is optional — the `?.` is its own — and Svelte's
compiler prints the flag, compiling `a.b?.<T>(x)` to `a?.b?.(x)`, which short-circuits on a
nullish `a` where the source throws. tsv writes each node's own `optional`
(`expected_ours.json`; acorn-typescript's tree is `expected_svelte.json`).

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections) (The callee of an optional call with type arguments).
