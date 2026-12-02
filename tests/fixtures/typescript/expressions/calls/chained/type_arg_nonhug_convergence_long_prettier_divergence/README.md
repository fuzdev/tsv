# type_arg_nonhug_convergence_long_prettier_divergence

A member chain whose last call holds a type literal written flat inside a type-argument list
prettier does not hug — an array or tuple of the literal, a second or first type argument, a
reference holding it (`Partial<{…}>`), an intersection whose other members are simple, a
`readonly` array, an array of a mapped type, an argument in redundant parens — too wide to fit
flat on its own line inside the expanded chain's broken `<…>`, while the chain's first line up to
the `<` fits. Both formatters share one fixed point — the chain stays flat, its `<…>` breaks and
the literal breaks inside it — but prettier needs 2 passes to reach it from the flat authoring;
tsv converges in one.

## Pattern

Source (flat): `const rows1 = db.where(filter).select<{ …wide… }[]>(columns);`

- **Prettier pass 1** (unstable): the flat literal carries no forced break, so the chain's
  one-line measurement reads the whole flat content, overflows, and the chain expands — the
  `<…>` breaks, and the literal, unfittable on its own line inside it, breaks for width.
- **Prettier pass 2** (stable): the now-multiline literal re-reads as authored-expanded (its
  newline after `{`), so the `<…>` holding it is broken and the chain's one-line measurement
  truncates at the `<` — the line up to it fits, and the chain collapses back to flat.

tsv prints the pass-2 form directly, in every position the chain can sit — a declarator, a call
argument, a property value, a returned `await`, a statement, and a Svelte template expression —
across an optional link, a non-null one, a `new` head, a short head that merges into the chain's
first line, a `this` head, a computed link, a call with no arguments, and a last call taking a
block-bodied or an expression-bodied callback. `unformatted_ours_flat` is the flat authoring
(ours normalizes in one pass; prettier's first pass is pinned by `prettier_intermediate_flat`);
`unformatted_expanded` is that first pass as an authoring, the broken chain, which both
formatters take to `input` in one pass.

The window is exact and the fixture pins both of its boundaries: at 100 the literal fits flat on
its own line inside the expanded chain's broken `<…>` — the line ends at the literal's `[]` (a call
with no arguments included), at its comma when a type argument follows, or, in an intersection
with two members after the literal, at the `&` after the first of them, where prettier breaks
again, with no comma even when a type argument follows — so the broken chain is the shared stable
form (one char wider and the chain stays flat); at the other end, at 100 the chain's first line up
to the `<` fits, while one char wider it does not, and both formatters keep the broken chain with
the literal broken inside it.

Controls, each keeping the broken chain in both formatters: an earlier call taking a function
argument (prettier's `lastGroupWillBreakAndOtherCallsHaveFunctionArguments`); a record holding
the literal after its key, and a tuple of the literal and another element, each fitting the
literal flat on its own line; and an empty type literal, with nothing to break. A statement
whose short head merges prints the chain on one line in both.

## Reason

Prettier bug (non-idempotent): from the flat authoring prettier's first pass is not a fixed
point. tsv prints prettier's own settled form in one pass — a convergence-speed divergence with a
single authoring-independent fixed point.

See [conformance_prettier_ts.md §TypeScript](../../../../../../../docs/conformance_prettier_ts.md#typescript) (Member-chain type-argument hug convergence).
