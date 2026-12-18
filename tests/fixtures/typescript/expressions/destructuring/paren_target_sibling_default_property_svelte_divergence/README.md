# Parenthesized object property-value target beside a later default — Svelte Divergence

`({ a: ({ b }), c: d = 1 } = x)` parenthesizes an object literal as a property value
inside an assignment target, beside a later element or value that is itself an `=`
assignment. tsv rejects it, as ecma262 does (a `ParenthesizedExpression` over a literal or
an assignment is no `DestructuringAssignmentTarget`, and the paren-free reprint is a
different, valid program); acorn accepts it because the later assignment clears its record
of the pair. The quirk, and why tsv keeps the spec's side, is in
[paren_target_sibling_default](../paren_target_sibling_default_svelte_divergence/).

**Upstream candidate**: acorn — a later `=` element clears `parenthesizedAssign`.

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections)
(non-simple assignment target).
