# Parenthesized literal target beside a later default — Svelte Divergence

`[({ b }), a = 1] = x` parenthesizes an object literal inside an assignment target. By
ecma262 a `ParenthesizedExpression` over a literal is no `DestructuringAssignmentTarget`,
and the paren-free reprint `[{ b }, a = 1] = x` is a different, valid program — a pattern
where the input held a pair. tsv rejects it, as it rejects every parenthesized literal or
assignment target ([paren_target](../paren_target/)'s `input_invalid_paren_*` files), and
as Svelte's own pattern paths do (`{#each xs as [({ b }), a = 1]}`).

acorn accepts it: it drops its record of the pair when a later element or value of that
literal or one enclosing it is itself an `=` assignment, here `a = 1`. Without that sibling
(`[({ b }), a] = x`) acorn rejects with `Assigning to rvalue`. tsv keeps the spec's side.

Because the canonical parser accepts the input, the rejection cannot be an
`input_invalid_*` fixture; `tsv_rejects.txt` pins tsv's rejection and
`expected_svelte.json` proves acorn still accepts. The siblings cover the same quirk over
other shapes: a parenthesized assignment
([assign](../paren_target_sibling_default_assign_svelte_divergence/)), a parenthesized
array ([array](../paren_target_sibling_default_array_svelte_divergence/)), a property
value ([property](../paren_target_sibling_default_property_svelte_divergence/)) and a
`for`-of head ([for_of](../paren_target_sibling_default_for_of_svelte_divergence/)).

**Upstream candidate**: acorn — a later `=` element clears `parenthesizedAssign`.

See [conformance_svelte_ts.md §TypeScript Corrections](../../../../../../docs/conformance_svelte_ts.md#typescript-corrections)
(non-simple assignment target).
