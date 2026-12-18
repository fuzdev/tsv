# A comment in the callee→`?.` gap of an optional call with arguments — Svelte Divergence

The shapes where both formatters keep the comment on the side of the `?.` the author wrote it ([conformance_prettier_ts_comments.md §Comment relocation](../../../../../../docs/conformance_prettier_ts_comments.md#comment-relocation)); the formatting divergences of the same gap are [callee_comment_optional_args_prettier_divergence](../callee_comment_optional_args_prettier_divergence/). The parse is the divergence here, through the rows with explicit type arguments (`fn /* c3 */?.<A>(a)`).

## Why tsv Differs

acorn-typescript marks the **callee** of an optional call with type arguments optional too
(`a.b?.<T>(x)` → the `MemberExpression` `a.b` reads `optional: true`; an `Identifier` callee
gains an `optional: true`). Only the call is optional — the `?.` is its own — and Svelte's
compiler prints the flag, compiling `a.b?.<T>(x)` to `a?.b?.(x)`, which short-circuits on a
nullish `a` where the source throws. tsv writes each node's own `optional`
(`expected_ours.json`; acorn-typescript's tree is `expected_svelte.json`).

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections) (The callee of an optional call with type arguments).
